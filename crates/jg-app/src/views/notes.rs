//! The notes with Pec, on the apron: what was said, what waits for the director, and the pocket to
//! write in.

use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled, TestSupportExt as _, Window, div, px,
};
use jg_protocol::jg_domain::common::ProjectId;
use jg_protocol::jg_domain::event::AskAnswer;
use jg_protocol::jg_domain::snapshot::RunSummary;

use crate::ids;
use crate::models::AppState;
use crate::models::project::ProjectModel;
use crate::theme::Look;
use crate::views::Screen;
use crate::views::director::{Bindings, Controls};
use crate::views::kit::{Ink, InkButton, apron, note, say, say_more};
use crate::views::needs_you::ask_words;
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
    /// The items at the last render.
    shown: usize,
    /// The view goes to the start of the newest item, until the director scrolls.
    follows: bool,
}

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
            shown: 0,
            follows: true,
        }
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

    /// What was said, then what Pec does now, then what waits for the director.
    fn items(&self, project: &ProjectModel, controls: &Controls, cx: &App) -> Vec<Div> {
        let look = Look::of(cx);
        let state = self.state.read(cx);
        let mut items = Vec::new();
        let mut streams = false;
        if let Some(chat) = &project.chat {
            let mut before = "";
            for (index, said) in chat.messages.iter().enumerate() {
                let words = spoken(&ids::message(index), &said.role, &said.text, false);
                items.push(if said.role == "director" {
                    div().flex().flex_col().child(note(words, None, &look))
                } else if said.role == before {
                    say_more(words)
                } else {
                    say(words, &look)
                });
                before = &said.role;
            }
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
