//! Settings: the connected tools, as the service reports them, and the "Reduce motion" switch.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div,
};

use crate::ids;
use crate::models::AppState;
use crate::models::tools::{API_KEYS, KNOWN, ToolsModel};
use crate::words;

/// One line per agent tool, then the API-key path. First run shows the same list.
pub fn tool_list(tools: &ToolsModel, cx: &App) -> Vec<AnyElement> {
    let theme = cx.theme();
    KNOWN
        .iter()
        .map(|(runtime, name)| (*runtime, *name, tools.status_text(runtime)))
        .chain([(API_KEYS, words::API_KEYS, words::LATER_VERSION.to_owned())])
        .map(|(runtime, name, status)| {
            div()
                .id(SharedString::from(ids::tool(runtime)))
                .role(Role::ListItem)
                .test_support()
                .aria_label(format!("{name}: {status}"))
                .flex()
                .justify_between()
                .py_2()
                .border_b_1()
                .border_color(theme.border)
                .child(name)
                .child(div().text_color(theme.muted_foreground).child(status))
                .into_any_element()
        })
        .collect()
}

#[derive(IntoElement)]
pub struct SettingsView {
    pub state: Entity<AppState>,
}

impl RenderOnce for SettingsView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let app = self.state.read(cx);
        let reduce = app.settings.reduce_motion;
        let tools = tool_list(&app.tools, cx);
        let state = self.state.clone();
        div()
            .size_full()
            .p_6()
            .flex()
            .flex_col()
            .gap_6()
            .max_w(gpui_kit::px(640.))
            .child(div().text_xl().child(words::SETTINGS))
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
                    .children(tools),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(words::MOTION))
                    .child(
                        Switch::new(ids::REDUCE_MOTION)
                            .checked(reduce)
                            .label(words::REDUCE_MOTION)
                            .on_click(move |checked, _, cx| {
                                let checked = *checked;
                                state.update(cx, |state, cx| state.set_reduce_motion(checked, cx));
                            }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(words::REDUCE_MOTION_HINT),
                    ),
            )
    }
}
