//! The notes with Pec, on the apron: what was said, what waits for the director, and the pocket to
//! write in.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, Entity, EventEmitter, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, RenderImage, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled, TestSupportExt as _,
    Window, div, px,
};
use jg_protocol::jg_domain::common::ProjectId;
use jg_protocol::jg_domain::event::AskAnswer;
use jg_protocol::jg_domain::note::{Note, NoteId, picture_path, time_text};
use jg_protocol::jg_domain::snapshot::{LogRef, RunSummary};
use jg_protocol::jg_domain::version::{Version, VersionState};

use time::OffsetDateTime;

use crate::ids;
use crate::models::AppState;
use crate::models::project::{ProjectModel, version_title};
use crate::theme::Look;
use crate::views::Screen;
use crate::views::director::{Bindings, Controls};
use crate::views::kit::{Ink, InkButton, apron, note, old, say, say_more};
use crate::views::needs_you::ask_words;
use crate::views::play::Choice;
use crate::views::point::strip;
use crate::words;

/// The lines of the pocket. More text makes it grow.
const LINES: usize = 2;
const MAX_LINES: usize = 6;

pub struct NotesView {
    pub project: ProjectId,
    bindings: Bindings,
    state: Entity<AppState>,
    input: Entity<TextareaState>,
    scroll: ScrollHandle,
    /// The pictures of the director's notes. `None` until one is there.
    pictures: HashMap<NoteId, Option<Arc<RenderImage>>>,
    /// The items at the last render.
    shown: usize,
    /// The view goes to the start of the newest item, until the director scrolls.
    follows: bool,
    /// The version that stands beside the one before it now.
    compares: Option<u32>,
}

impl EventEmitter<Choice> for NotesView {}

impl NotesView {
    pub fn new(
        state: Entity<AppState>,
        project: ProjectId,
        bindings: Bindings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(LINES, MAX_LINES)
                .submit_on_enter(true)
                .placeholder(words::TELL_PEC)
        });
        cx.subscribe_in(&input, window, |view, _, event, window, cx| match event {
            InputEvent::PressEnter { shift: false, .. } => view.send(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        })
        .detach();
        Self {
            project,
            bindings,
            state,
            input,
            scroll: ScrollHandle::new(),
            pictures: HashMap::new(),
            shown: 0,
            follows: true,
            compares: None,
        }
    }

    pub fn compares(&mut self, version: Option<u32>, cx: &mut Context<Self>) {
        self.compares = version;
        cx.notify();
    }

    fn send(&self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.input.read(cx).value();
        let text = value.trim();
        if text.is_empty() {
            return;
        }
        if let Some(send) = (self.bindings)(&self.state, cx).send {
            send(text.to_owned(), cx);
            self.input
                .update(cx, |input, cx| input.set_value("", window, cx));
            cx.notify();
        }
    }

    /// Reads the picture of each new note.
    fn load_pictures(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let Some(project) = &state.project else {
            return;
        };
        let project = project.read(cx);
        let messages = project.chat.iter().flat_map(|chat| &chat.messages);
        let new: Vec<Note> = messages
            .filter_map(|said| said.note.clone())
            .filter(|note| !self.pictures.contains_key(&note.id))
            .collect();
        for note in new {
            let bytes = state.source.read_blob(&project.id, &picture_path(&note.id));
            self.pictures.insert(note.id.clone(), None);
            cx.spawn(async move |this, cx| {
                let Ok(bytes) = bytes.await else { return };
                let picture = cx.background_spawn(async move { strip(&bytes, &note.point) });
                let picture = picture.await;
                let _ = this.update(cx, |view, cx| {
                    view.pictures.insert(note.id, picture);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// The change that stands beside the one before it now, or the newest one that the director did
    /// not decide about.
    fn new_version(&self, project: &ProjectModel, look: &Look, cx: &Context<Self>) -> Option<Div> {
        let compared = self.compares.and_then(|number| project.version(number));
        let version = compared.or_else(|| project.new_versions().pop())?;
        let number = version.number;
        let what = version.what.as_deref().unwrap_or_default();
        let text = format!("**{}** {} {what}", version_title(version), words::IS_READY);
        let buttons = div().flex().flex_wrap().gap(px(8.));
        let buttons = if self.compares == Some(number) {
            buttons.child(
                InkButton::new(ids::TRY_IT, words::TRY_IT)
                    .icon(Ink::Play)
                    .mint()
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Choice::Try(number)))),
            )
        } else {
            buttons
                .child(
                    InkButton::new(ids::SEE_CHANGE, words::SEE_WHAT_CHANGED)
                        .icon(Ink::Eye)
                        .mint()
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(Choice::See(number)))),
                )
                .child(
                    InkButton::new(ids::KEEP_NEW, words::KEEP_IT)
                        .icon(Ink::Check)
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(Choice::Keep(number)))),
                )
        };
        let words = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(spoken(ids::NEW_VERSION, "agent", text.trim(), false))
            .child(buttons);
        Some(say(words, look))
    }

    /// What was said, then what Pec does now, then what waits for the director.
    fn items(&self, project: &ProjectModel, controls: &Controls, cx: &Context<Self>) -> Vec<Div> {
        let look = Look::of(cx);
        let state = self.state.read(cx);
        let mut items = Vec::new();
        let mut streams = false;
        if let Some(chat) = &project.chat {
            let mut before = "";
            let mut decided = decided(project, &chat.cursor.log).into_iter().peekable();
            for (index, said) in chat.messages.iter().enumerate() {
                while let Some(version) = decided.next_if(|v| v.decided < Some(said.at)) {
                    items.push(old_version(version, &look));
                    before = "";
                }
                let words = spoken(&ids::message(index), &said.role, &said.text, false);
                items.push(if said.role == "director" {
                    let picture = said.note.as_ref().and_then(|note| {
                        let picture = self.pictures.get(&note.id)?.clone()?;
                        Some((picture.into(), time_text(note.point.step)))
                    });
                    div().flex().flex_col().child(note(words, picture, &look))
                } else if said.role == before {
                    say_more(words)
                } else {
                    say(words, &look)
                });
                before = &said.role;
            }
            items.extend(decided.map(|version| old_version(version, &look)));
            streams = !chat.streaming.is_empty();
            if streams {
                let words = spoken(ids::CHAT_STREAMING, "agent", &chat.streaming, true);
                items.push(say(words, &look));
            }
        }
        if items.is_empty() {
            let hello = format!("**{}** {}", words::NO_MESSAGES, words::NO_MESSAGES_TEXT);
            items.push(say(spoken("chat-empty", "agent", &hello, false), &look));
        }
        items.extend(self.new_version(project, &look, cx));
        if project.producer_is_working() && !streams {
            items.push(say(
                div()
                    .id(ids::PEC_WORKS)
                    .test_support()
                    .aria_label(words::PEC_WORKS)
                    .text_color(look.soft)
                    .child(words::PEC_WORKS),
                &look,
            ));
        }
        for run in project.open_asks() {
            items.push(say(ask(&run.summary, controls, &look), &look));
        }
        let waits = state.needs_you_count(cx) + controls.failed_checks.len();
        if waits > 0 {
            let text = if waits == controls.failed_checks.len() {
                words::CHECK_FAILED_AGAIN.to_owned()
            } else {
                state.needs_you_text(cx).unwrap_or_default()
            };
            let to = if state.tools.none_found() {
                Screen::Settings
            } else {
                Screen::NeedsYou
            };
            let go = self.state.clone();
            items.push(say(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(8.))
                    .child(text)
                    .child(
                        InkButton::new(ids::SHOW_ME, words::SHOW_ME)
                            .icon(Ink::Eye)
                            .on_click(move |_, _, cx| {
                                go.update(cx, |state, cx| state.show(to, cx));
                            }),
                    ),
                &look,
            ));
        } else if let Some((title, body)) = project.paused_summary(state.clock.offset()) {
            let text = format!("**{title}.** {body}");
            items.push(say(spoken("notes-paused", "agent", &text, false), &look));
        }
        items
    }
}

/// What the director decided about the versions on the day of the chat, the oldest first.
fn decided<'a>(project: &'a ProjectModel, log: &LogRef) -> Vec<&'a Version> {
    let mut versions = project.versions();
    versions.retain(|version| {
        let day = version.decided.map(OffsetDateTime::date);
        matches!(log, LogRef::Chat(chat) if day == Some(*chat))
    });
    versions.sort_by_key(|version| version.decided);
    versions
}

fn old_version(version: &Version, look: &Look) -> Div {
    let did = if version.state == VersionState::Left {
        words::YOU_WENT_BACK
    } else {
        words::YOU_KEPT
    };
    old(
        &format!("{} {}", words::VERSION, version.number),
        &format!("{did} {}", version_title(version)),
        look,
    )
}

/// The words of a note, as Markdown.
fn spoken(id: &str, role: &str, text: &str, streams: bool) -> AnyElement {
    let who = if role == "director" {
        words::YOU
    } else {
        words::PEC
    };
    div()
        .id(SharedString::from(id.to_owned()))
        .role(Role::Group)
        .test_support()
        .aria_label(format!("{who}: {text}"))
        .child(
            TextView::markdown(SharedString::from(format!("{id}-text")), text.to_owned())
                .stream_fade(streams),
        )
        .into_any_element()
}

/// A goblin asks before it does something.
fn ask(run: &RunSummary, controls: &Controls, look: &Look) -> AnyElement {
    let Some(ask) = &run.ask else {
        return div().into_any_element();
    };
    let id = ids::request(&run.run);
    let (kind, scope) = ask_words(ask.kind);
    let button = |suffix: &str, label: &'static str, answer: AskAnswer| {
        let submit = controls.answer.clone();
        let request = (run.run.clone(), ask.ask.clone(), answer);
        InkButton::new(SharedString::from(format!("{id}-{suffix}")), label)
            .disabled(submit.is_none())
            .on_click(move |_, _, cx| {
                if let Some(submit) = &submit {
                    submit(request.clone(), cx);
                }
            })
    };
    let who = super::department_name(run.department);
    div()
        .id(SharedString::from(id.clone()))
        .role(Role::Group)
        .test_support()
        .aria_label(format!("{who} · {kind} · {}", ask.summary))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .child(
                    div()
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(format!("{who} · {kind}")),
                )
                .child(ask.summary.clone()),
        )
        .children(ask.paths.iter().map(|path| {
            div()
                .text_size(px(13.))
                .text_color(look.soft)
                .child(path.to_string())
        }))
        .child(div().text_size(px(13.)).text_color(look.soft).child(scope))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(10.))
                .child(button("allow", words::ALLOW_ONCE, AskAnswer::AllowOnce).mint())
                .child(button("deny", words::DENY, AskAnswer::Deny)),
        )
        .into_any_element()
}

impl Render for NotesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.load_pictures(cx);
        let look = Look::of(cx);
        let Some(project) = self.state.read(cx).project.clone() else {
            return div();
        };
        let controls = (self.bindings)(&self.state, cx);
        let items = self.items(project.read(cx), &controls, cx);
        if items.len() != self.shown {
            self.shown = items.len();
            self.follows = true;
        }
        if self.follows {
            self.scroll.scroll_to_top_of_item(items.len() - 1);
        }
        let connected = controls.send.is_some();
        let can_send = connected && !self.input.read(cx).value().trim().is_empty();
        let log = div()
            .id("notes")
            .size_full()
            // Room for the shadow of a button.
            .pb(px(5.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_scroll(cx.listener(|view, _, _, _| view.follows = false))
            // Few notes stand at the bottom, near the pocket.
            .children(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| item.flex_none().when(index == 0, Styled::mt_auto)),
            );
        let pocket = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div().id(ids::CHAT_INPUT).test_support().child(
                    Textarea::new(&self.input)
                        .appearance(false)
                        .accessibility_id(ids::CHAT_INPUT)
                        .aria_label(words::TELL_PEC),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .pl(px(4.))
                            .text_size(px(13.))
                            .line_height(px(17.))
                            .text_color(look.soft)
                            .children((!connected).then_some(words::NEEDS_AGENTS)),
                    )
                    .child(
                        InkButton::new(ids::CHAT_SEND, words::SEND)
                            .round(Ink::Send)
                            .disabled(!can_send)
                            .on_click(cx.listener(|view, _, window, cx| view.send(window, cx))),
                    ),
            );
        apron(words::NOTES_WITH_PEC, log, [], pocket, &look)
    }
}
