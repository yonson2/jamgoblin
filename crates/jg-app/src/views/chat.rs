//! The producer chat: the chat log, the reply as it streams, and a draft for this project.

use super::director::Bindings;
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::text::TextView;
use gpui_kit::component::theme::Theme;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px, relative,
};
use jg_protocol::jg_domain::common::ProjectId;

use crate::ids;
use crate::models::AppState;
use crate::views::Screen;
use crate::views::parts::needs_you_icon;
use crate::views::parts::{
    CONTENT_WIDTH, Tone, banner, empty_state, notice, open_button, page_title,
};
use crate::words;

pub struct ChatView {
    pub project: ProjectId,
    bindings: Bindings,
    state: Entity<AppState>,
    input: Entity<InputState>,
    scroll: ScrollHandle,
    /// Messages shown at the last render: a new one scrolls the log down.
    shown: usize,
}

impl ChatView {
    pub fn new(
        state: Entity<AppState>,
        project: ProjectId,
        bindings: Bindings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(words::CHAT_PLACEHOLDER));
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
        }
    }
    fn send(&self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.input.read(cx).value();
        let text = value.trim();
        if text.is_empty()
            || self
                .state
                .read(cx)
                .project
                .as_ref()
                .is_none_or(|p| p.read(cx).id != self.project)
        {
            return;
        }
        if let Some(send) = (self.bindings)(&self.state, cx).send {
            send(text.to_owned(), cx);
            self.input
                .update(cx, |input, cx| input.set_value("", window, cx));
            cx.notify();
        }
    }
}

fn message(id: &str, who: &'static str, text: String, fade: bool, theme: &Theme) -> AnyElement {
    let director = who == words::YOU;
    let bubble = div()
        .id(SharedString::from(id.to_owned()))
        .role(Role::Group)
        .test_support()
        .aria_label(format!("{who}: {text}"))
        .max_w(relative(0.75))
        .flex()
        .flex_col()
        .gap_1()
        .px_4()
        .py_2p5()
        .rounded_xl();
    let bubble = match (director, theme.mode.is_dark()) {
        (false, false) => bubble.bg(theme.muted),
        (false, true) => bubble.bg(theme.foreground.opacity(0.08)),
        (true, false) => bubble.bg(theme.accent),
        (true, true) => bubble.bg(theme.primary.opacity(0.35)),
    };
    div()
        .flex()
        .when(director, gpui_kit::Styled::justify_end)
        .child(bubble.child(
            TextView::markdown(SharedString::from(format!("{id}-text")), text).stream_fade(fade),
        ))
        .into_any_element()
}

impl Render for ChatView {
    #[allow(clippy::too_many_lines, reason = "one element tree")]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let state = self.state.read(cx);
        let project = state.project.clone();
        let controls = (self.bindings)(&self.state, cx);
        let (needs_you, text) = controls.attention(state, cx);
        let connected = controls.send.is_some();
        let can_send = connected && !self.input.read(cx).value().trim().is_empty();
        let mut log: Vec<AnyElement> = Vec::new();
        if let Some(chat) = project
            .as_ref()
            .and_then(|project| project.read(cx).chat.as_ref())
        {
            for (index, said) in chat.messages.iter().enumerate() {
                let who = if said.role == "director" {
                    words::YOU
                } else {
                    words::PRODUCER
                };
                log.push(message(
                    &ids::message(index),
                    who,
                    said.text.clone(),
                    false,
                    &theme,
                ));
            }
            if !chat.streaming.is_empty() {
                log.push(message(
                    ids::CHAT_STREAMING,
                    words::PRODUCER,
                    chat.streaming.clone(),
                    true,
                    &theme,
                ));
            }
        }
        if log.len() != self.shown {
            self.shown = log.len();
            self.scroll.scroll_to_bottom();
        }
        let log = if log.is_empty() {
            empty_state(
                "chat-empty",
                words::NO_MESSAGES,
                words::NO_MESSAGES_TEXT,
                IconName::MessageSquare,
                None,
                &theme,
            )
            .into_any_element()
        } else {
            div()
                .w_full()
                .max_w(px(CONTENT_WIDTH))
                .flex()
                .flex_col()
                .gap_4()
                .children(log)
                .into_any_element()
        };
        let tool_only = state.tools.none_found() && needs_you == 1;
        let paused = project
            .as_ref()
            .and_then(|project| project.read(cx).paused_summary(state.clock.offset()));
        let kind_icon = needs_you_icon(project.as_ref().map(|project| project.read(cx)));
        let answer_in_chat = needs_you == 1
            && project.as_ref().is_some_and(|p| {
                p.read(cx)
                    .decisions()
                    .any(|d| d.choice.is_none() && d.options.is_empty())
            });
        let strip = (needs_you > 0 && !answer_in_chat).then(|| {
            let button = if tool_only {
                open_button(
                    "chat-strip-open-settings",
                    words::OPEN_SETTINGS,
                    Screen::Settings,
                    &self.state,
                )
            } else {
                open_button(
                    "chat-strip-open-needs-you",
                    words::OPEN_NEEDS_YOU,
                    Screen::NeedsYou,
                    &self.state,
                )
            };
            notice(Tone::Warning, &theme)
                .child(
                    Icon::new(if tool_only {
                        IconName::TriangleAlert
                    } else {
                        kind_icon
                    })
                    .size(px(16.)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(text.clone().unwrap_or_default()),
                )
                .child(button)
        });
        // A pause with nothing else waiting: Chat is where the director asks why nothing moves.
        let pause = paused
            .filter(|_| needs_you == 0)
            .map(|(title, body)| banner(Tone::Neutral, IconName::Clock, title, Some(body), &theme));

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .px_8()
                    .pt_4()
                    .pb_2()
                    .flex()
                    .gap_3()
                    .items_center()
                    .child(super::kit::crew(super::kit::Pose::PecPoint, 72., false))
                    .child(page_title(words::PEC_CHAT)),
            )
            .child(
                div()
                    .id("chat-log")
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_8()
                    .py_4()
                    .flex()
                    .flex_col()
                    .child(log),
            )
            .child(
                div()
                    .px_8()
                    .pt_3()
                    .pb_4()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .max_w(px(CONTENT_WIDTH))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(strip)
                            .children(pause)
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        div().flex_1().min_w_0().child(
                                            Input::new(&self.input)
                                                .id(ids::CHAT_INPUT)
                                                .accessibility_id(ids::CHAT_INPUT)
                                                .aria_label(words::CHAT_PLACEHOLDER)
                                                .bg(theme.popover)
                                                .border_color(theme.border),
                                        ),
                                    )
                                    .child(
                                        Button::new(ids::CHAT_SEND)
                                            .primary()
                                            .label(words::SEND)
                                            .when(!connected, |button| {
                                                button.tooltip(words::NEEDS_AGENTS)
                                            })
                                            .disabled(!can_send)
                                            .on_click(cx.listener(|view, _, window, cx| {
                                                view.send(window, cx);
                                            })),
                                    ),
                            )
                            .child(div().text_xs().text_color(theme.muted_foreground).child(
                                if connected {
                                    words::CHAT_HINT
                                } else {
                                    words::NEEDS_AGENTS_HINT
                                },
                            )),
                    ),
            )
    }
}
