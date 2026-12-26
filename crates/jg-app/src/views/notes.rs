//! The notes with Pec, on the apron: what was said, what waits for the director, and the pocket to
//! write in.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, Entity, EventEmitter, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, RenderImage, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled, TestSupportExt as _, Window, div, px,
};
use jg_protocol::jg_domain::common::{DecisionId, ProjectId, RunId};
use jg_protocol::jg_domain::note::{Note, NoteId, picture_path, time_text};
use jg_protocol::jg_domain::version::{Version, VersionState};

use time::OffsetDateTime;

use crate::ids;
use crate::models::AppState;
use crate::models::chat::ChatModel;
use crate::models::project::{ProjectModel, version_title};
use crate::theme::Look;
use crate::views::director::{Bindings, Controls};
use crate::views::kit::motion::{Glide, enter, pulse};
use crate::views::kit::{Ink, InkButton, apron, note, old, say, say_more, soft_edge};
use crate::views::play::Choice;
use crate::views::point::strip;
use crate::views::question::question;
use crate::views::waits::{waits, works};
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
    /// The answer that the director picked, and did not use yet.
    picked: Option<(DecisionId, String)>,
    /// The pocket asks for another answer to a question.
    asked: bool,
    /// The work that the director looks at.
    work: Option<RunId>,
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
            picked: None,
            asked: false,
            work: None,
        }
    }

    /// The director picks an answer. When it is in the game, it plays.
    pub(super) fn pick(
        &mut self,
        question: DecisionId,
        answer: String,
        way: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.picked = Some((question, answer));
        self.follows = true;
        if let Some(way) = way {
            cx.emit(Choice::TryWay(way));
        }
        cx.notify();
    }

    /// The pocket says what the director can write.
    fn say_what_to_write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let project = self.state.read(cx).project.as_ref();
        let asked = project.is_some_and(|project| {
            let question = project.read(cx).question();
            question.is_some_and(|question| !question.options.is_empty())
        });
        if asked != std::mem::replace(&mut self.asked, asked) {
            let words = if asked {
                words::ANOTHER_WAY
            } else {
                words::TELL_PEC
            };
            self.input
                .update(cx, |input, cx| input.set_placeholder(words, window, cx));
        }
    }

    /// A message that the service refused goes back into the pocket.
    fn take_back(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut text) = self.state.update(cx, |state, _| state.unsent.take()) else {
            return;
        };
        let newer = self.input.read(cx).value();
        if !newer.trim().is_empty() {
            text = format!("{text}\n{newer}");
        }
        self.input
            .update(cx, |input, cx| input.set_value(text, window, cx));
    }

    /// Goes to what waits for the director.
    pub fn show_newest(&mut self, cx: &mut Context<Self>) {
        self.follows = true;
        cx.notify();
    }

    pub fn compares(&mut self, version: Option<u32>, cx: &mut Context<Self>) {
        self.compares = version;
        cx.notify();
    }

    /// The jar of a goblin at work: a click shows a note about it, and another click hides it.
    pub fn look_at(&mut self, run: RunId, cx: &mut Context<Self>) {
        self.work = (self.work.as_ref() != Some(&run)).then_some(run);
        self.follows = true;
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
        let messages = project.chat.iter().flat_map(ChatModel::said);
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
    fn new_version(
        &self,
        project: &ProjectModel,
        look: &Look,
        cx: &Context<Self>,
    ) -> Option<(String, Div)> {
        let compared = self.compares.and_then(|number| project.version(number));
        let version = compared.or_else(|| project.new_versions().pop())?;
        let number = version.number;
        let what = version.what.as_deref().unwrap_or_default();
        let second = project.second_opinion(version).unwrap_or_default();
        let text = format!(
            "**{}** {} {what}\n\n{second}",
            version_title(version),
            words::IS_READY
        );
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
        Some((format!("new-{number}"), say(words, look)))
    }

    /// What was said, then what Pec does now, then what waits for the director.
    fn items(
        &self,
        project: &ProjectModel,
        controls: &Controls,
        cx: &Context<Self>,
    ) -> Vec<(String, Div)> {
        let look = Look::of(cx);
        let mut items = Vec::new();
        let mut streams = false;
        if let Some(chat) = &project.chat {
            let mut before = "";
            let mut decided = decided(project, chat).into_iter().peekable();
            for (index, said) in chat.said().enumerate() {
                while let Some(version) = decided.next_if(|v| v.decided < Some(said.at)) {
                    items.push((old_id(version), old_version(version, &look)));
                    before = "";
                }
                let words = spoken(&ids::message(index), &said.role, &said.text, false);
                let item = if said.role == "director" {
                    let picture = said.note.as_ref().and_then(|note| {
                        let picture = self.pictures.get(&note.id)?.clone()?;
                        Some((picture.into(), time_text(note.point.step)))
                    });
                    div().flex().flex_col().child(note(words, picture, &look))
                } else if said.role == before {
                    say_more(words)
                } else {
                    say(words, &look)
                };
                items.push((ids::message(index), item));
                before = &said.role;
            }
            items.extend(decided.map(|version| (old_id(version), old_version(version, &look))));
            streams = !chat.streaming.is_empty();
            if streams {
                let words = spoken(ids::CHAT_STREAMING, "agent", &chat.streaming, true);
                // The whole message comes to the same place.
                items.push((ids::message(chat.said().count()), say(words, &look)));
            }
        }
        if items.is_empty() {
            let hello = format!("**{}** {}", words::NO_MESSAGES, words::NO_MESSAGES_TEXT);
            let hello = spoken("chat-empty", "agent", &hello, false);
            items.push(("empty".to_owned(), say(hello, &look)));
        }
        items.extend(self.new_version(project, &look, cx));
        if project.producer_is_working() && !streams {
            let words = div()
                .id(ids::PEC_WORKS)
                .test_support()
                .aria_label(words::PEC_WORKS)
                .text_color(look.soft)
                .child(pulse("works", 0, div().child(words::PEC_WORKS)));
            items.push((ids::PEC_WORKS.to_owned(), say(words, &look)));
        }
        let waits = waits(project, &self.state, controls, &look, cx);
        let waits = waits.into_iter().enumerate();
        items.extend(waits.map(|(index, item)| (format!("waits-{index}"), item)));
        if let Some(decision) = project.question() {
            let picked = self.picked.as_ref().filter(|(id, _)| *id == decision.id);
            let picked = picked.map(|(_, answer)| answer.as_str());
            let decide = controls.decide.clone();
            let question = question(decision, picked, decide, &look, cx);
            items.push((format!("asks-{}", decision.id), question));
        }
        let work = self.work.as_ref().and_then(|run| project.run(run));
        let work = work.and_then(|run| works(&run.summary, project, &self.state, controls, &look));
        items.extend(work.map(|work| ("work".to_owned(), work)));
        items
    }
}

/// What the director decided about the versions since the chat starts, the oldest first.
fn decided<'a>(project: &'a ProjectModel, chat: &ChatModel) -> Vec<&'a Version> {
    let first = chat.said().next().map(|said| said.at.date());
    let mut versions = project.versions();
    versions.retain(|version| {
        let day = version.decided.map(OffsetDateTime::date);
        day.is_some_and(|day| first.is_some_and(|first| first <= day))
    });
    versions.sort_by_key(|version| version.decided);
    versions
}

fn old_id(version: &Version) -> String {
    format!("old-{}", version.number)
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
pub(super) fn spoken(id: &str, role: &str, text: &str, streams: bool) -> AnyElement {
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

impl Render for NotesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.load_pictures(cx);
        self.say_what_to_write(window, cx);
        self.take_back(window, cx);
        let look = Look::of(cx);
        let Some(project) = self.state.read(cx).project.clone() else {
            return div();
        };
        let controls = (self.bindings)(&self.state, cx);
        let project = project.read(cx);
        let items = self.items(project, &controls, cx);
        let picked = self.picked.as_ref().map(|(id, _)| *id);
        let answered = picked.is_some() && picked == project.question().map(|it| it.id);
        if items.len() != self.shown {
            self.shown = items.len();
            self.follows = true;
        }
        if self.follows {
            // The button that uses an answer is under the answers.
            if answered {
                self.scroll.scroll_to_bottom();
            } else {
                self.scroll.scroll_to_top_of_item(items.len() - 1);
            }
        }
        let can_send = controls.send.is_some() && !self.input.read(cx).value().trim().is_empty();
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
            .children(items.into_iter().enumerate().map(|(index, (id, item))| {
                let item = item.flex_none().when(index == 0, Styled::mt_auto);
                let id = SharedString::from(id);
                Glide::new(id.clone(), enter(id, 0, item)).follows(self.follows)
            }));
        // The notes go under the name of the apron.
        let scrolled = self.scroll.offset().y < px(0.);
        let log = div()
            .relative()
            .size_full()
            .child(log)
            .when(scrolled, |log| log.child(soft_edge(look.cloth)));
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
                div().flex().justify_end().child(
                    InkButton::new(ids::CHAT_SEND, words::SEND)
                        .round(Ink::Send)
                        .disabled(!can_send)
                        .on_click(cx.listener(|view, _, window, cx| view.send(window, cx))),
                ),
            );
        apron(words::NOTES_WITH_PEC, log, [], pocket, &look)
    }
}
