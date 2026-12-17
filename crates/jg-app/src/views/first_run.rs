//! First run: the welcome text, the tool check and "Make a new game" (disabled in M1).

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Role, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};

use crate::ids;
use crate::models::AppState;
use crate::views::settings::tool_list;
use crate::words;

#[derive(IntoElement)]
pub struct FirstRunView {
    pub state: Entity<AppState>,
}

impl RenderOnce for FirstRunView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let tools = &self.state.read(cx).tools;
        let missing = tools.get("claude-code").is_some_and(|tool| !tool.installed);
        let list = tool_list(tools, cx);
        let mut column = div()
            .id(ids::FIRST_RUN)
            .w_full()
            .max_w(px(520.))
            .flex()
            .flex_col()
            .gap_6()
            .child(div().text_2xl().child(words::WELCOME))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(words::WELCOME_TEXT),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .pb_2()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(words::CONNECTED_TOOLS),
                    )
                    .children(list),
            );
        if missing {
            column = column.child(
                div()
                    .id(ids::NEEDS_CLAUDE_CODE)
                    .role(Role::Alert)
                    .test_support()
                    .aria_label(words::NEEDS_CLAUDE_CODE)
                    .py_1()
                    .pl_3()
                    .border_l_4()
                    .border_color(theme.danger)
                    .child(words::NEEDS_CLAUDE_CODE),
            );
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                column.child(
                    div().flex().child(
                        Button::new(ids::MAKE_NEW_GAME)
                            .primary()
                            .label(words::MAKE_NEW_GAME)
                            .tooltip(words::NEEDS_AGENTS)
                            .disabled(true),
                    ),
                ),
            )
    }
}
