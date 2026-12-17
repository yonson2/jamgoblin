//! The producer chat: the chat log, the reply as it streams, and the input (disabled in M1).

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::text::TextView;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div,
};

use crate::ids;
use crate::models::AppState;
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

fn message(id: &str, who: &'static str, text: String, fade: bool) -> AnyElement {
    div()
        .id(SharedString::from(id.to_owned()))
        .role(Role::Group)
        .test_support()
        .aria_label(format!("{who}: {text}"))
        .flex()
        .flex_col()
        .gap_1()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(who))
        .child(TextView::markdown(SharedString::from(format!("{id}-text")), text).stream_fade(fade))
        .into_any_element()
}

impl Render for ChatView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let project = self.state.read(cx).project.clone();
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
                log.push(message(&ids::message(index), who, said.text.clone(), false));
            }
            if !chat.streaming.is_empty() {
                log.push(message(
                    ids::CHAT_STREAMING,
                    words::PRODUCER,
                    chat.streaming.clone(),
                    true,
                ));
            }
        }
        if log.is_empty() {
            log.push(div().child(words::NO_MESSAGES).into_any_element());
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("chat-log")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .children(log),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .p_4()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .id(ids::CHAT_INPUT)
                            .flex_1()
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
    }
}
