//! The producer chat: the chat log, the reply as it streams, and the input (disabled in M1).

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::text::TextView;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px, relative,
};

use crate::ids;
use crate::models::AppState;
use crate::views::Screen;
use crate::views::parts::needs_you_icon;
use crate::views::parts::{
    CONTENT_WIDTH, Tone, banner, empty_state, notice, open_button, page_title,
};
use crate::words;

pub struct ChatView {
    state: Entity<AppState>,
    input: Entity<InputState>,
    scroll: ScrollHandle,
    /// Messages shown at the last render: a new one scrolls the log down.
    shown: usize,
}

impl ChatView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(words::CHAT_PLACEHOLDER));
        Self {
            state,
            input,
            scroll: ScrollHandle::new(),
            shown: 0,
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
        let needs_you = state.needs_you_count(cx);
        let text = state.needs_you_text(cx);
        let first = project.as_ref().and_then(|project| {
            let project = project.read(cx);
            project
                .needs_you()
                .first()
                .map(|item| project.needs_you_title(item))
        });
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
        let tool_only = needs_you == 1 && first.is_none();
        let paused = project
            .as_ref()
            .and_then(|project| project.read(cx).paused_summary(state.clock.offset()));
        let kind_icon = needs_you_icon(project.as_ref().map(|project| project.read(cx)));
        let strip = (needs_you > 0).then(|| {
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
            .child(div().px_8().pt_6().pb_2().child(page_title(words::CHAT)))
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
                                        div()
                                            .id(ids::CHAT_INPUT)
                                            .flex_1()
                                            .min_w_0()
                                            .tooltip(|window, cx| {
                                                Tooltip::new(words::NEEDS_AGENTS).build(window, cx)
                                            })
                                            .child(
                                                // A disabled input on the card surface, so it
                                                // is no second notice under the banner.
                                                Input::new(&self.input)
                                                    .disabled(true)
                                                    .bg(theme.popover)
                                                    .border_color(theme.border.opacity(0.6)),
                                            ),
                                    )
                                    .child(
                                        Button::new(ids::CHAT_SEND)
                                            .primary()
                                            .label(words::SEND)
                                            .tooltip(words::NEEDS_AGENTS)
                                            .disabled(true),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(words::NEEDS_AGENTS_HINT),
                            ),
                    ),
            )
    }
}
