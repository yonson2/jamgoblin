//! The producer chat: the chat log, the reply as it streams, and the input (disabled in M1).

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::text::TextView;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px, relative,
};

use crate::ids;
use crate::models::AppState;
use crate::views::Screen;
use crate::views::parts::{CONTENT_WIDTH, Tone, empty_state, notice, open_button, page_title};
use crate::words;

pub struct ChatView {
    state: Entity<AppState>,
    input: Entity<InputState>,
}

impl ChatView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(words::CHAT_PLACEHOLDER));
        Self { state, input }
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
    let bubble = if director {
        bubble.bg(theme.accent)
    } else {
        bubble
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(who),
            )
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
        let project = self.state.read(cx).project.clone();
        let needs_you = project
            .as_ref()
            .map_or(0, |project| project.read(cx).needs_you().len());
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
        let log = if log.is_empty() {
            let action = (needs_you > 0).then(|| {
                open_button(
                    "chat-open-needs-you",
                    words::OPEN_NEEDS_YOU,
                    Screen::NeedsYou,
                    &self.state,
                )
            });
            empty_state(
                "chat-empty",
                words::NO_MESSAGES,
                words::NO_MESSAGES_TEXT,
                IconName::MessageSquare,
                action,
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
        let strip = (needs_you > 0).then(|| {
            let text = if needs_you == 1 {
                format!("1 {}", words::THING_NEEDS_YOU)
            } else {
                format!("{needs_you} {}", words::THINGS_NEED_YOU)
            };
            notice(Tone::Danger, &theme)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text),
                )
                .child(open_button(
                    "chat-strip-open-needs-you",
                    words::OPEN_NEEDS_YOU,
                    Screen::NeedsYou,
                    &self.state,
                ))
        });

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().px_8().pt_6().pb_2().child(page_title(words::CHAT)))
            .child(
                div()
                    .id("chat-log")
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
                    .flex()
                    .flex_col()
                    .gap_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .children(strip)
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
                                    .child(Input::new(&self.input).disabled(true)),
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
            )
    }
}
