//! Settings: the agent tools, as the service reports them, and the "Reduce motion" switch.

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::switch::Switch;
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::ids;
use crate::models::AppState;
use crate::models::tools::{API_KEYS, KNOWN, ToolsModel};
use crate::views::parts::{CONTENT_WIDTH, Tone, banner, card, chip, page, section_title};
use crate::words;

/// One row per agent tool, then the API-key path, in a card. First run shows the same list.
/// The agent tools and their state. With `details`, also the versions and the API key row.
pub fn tool_list(tools: &ToolsModel, details: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    // With no tool at all, installing one is the only next step, so its buttons are filled.
    let missing = tools.none_found();
    let row = |runtime: &str, name: &str, maker: &str, label: String, first: bool| {
        div()
            .id(SharedString::from(ids::tool(runtime)))
            .role(Role::ListItem)
            .test_support()
            .aria_label(label)
            .flex()
            .items_center()
            .gap_4()
            .px_4()
            .py_2p5()
            .when(!first, |row| {
                row.border_t_1().border_color(theme.border.opacity(0.6))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.to_owned()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(maker.to_owned()),
                    ),
            )
    };
    let mut list = card(theme).flex().flex_col();
    for (index, known) in KNOWN.iter().enumerate() {
        let status = tools.status_text(known.runtime);
        let label = format!("{}: {status}", known.name);
        let tool = tools.get(known.runtime);
        let state: AnyElement = match tool {
            None => chip(words::CHECKING, Tone::Neutral, theme).into_any_element(),
            Some(tool) if tool.installed => div()
                .flex()
                .items_center()
                .gap_2()
                .child(chip(words::INSTALLED, Tone::Good, theme))
                .children(tool.version.clone().filter(|_| details).map(|version| {
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(version)
                }))
                .into_any_element(),
            Some(_) => {
                let url = known.install;
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(chip(words::NOT_INSTALLED, Tone::Warning, theme))
                    .child(
                        Button::new(SharedString::from(format!("install-{}", known.runtime)))
                            .when(missing, ButtonVariants::primary)
                            .icon(IconName::ExternalLink)
                            .label(words::HOW_TO_INSTALL)
                            .on_click(move |_, _, cx| cx.open_url(url)),
                    )
                    .into_any_element()
            }
        };
        list =
            list.child(row(known.runtime, known.name, known.maker, label, index == 0).child(state));
    }
    if !details {
        return list.into_any_element();
    }
    list.child(
        row(
            API_KEYS,
            words::API_KEYS,
            words::ANY_PROVIDER,
            format!("{}: {}", words::API_KEYS, words::LATER_VERSION),
            false,
        )
        .text_color(theme.muted_foreground)
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(words::LATER_VERSION),
        ),
    )
    .into_any_element()
}

#[derive(IntoElement)]
pub struct SettingsView {
    pub state: Entity<AppState>,
}

impl RenderOnce for SettingsView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let app = self.state.read(cx);
        let reduce = app.settings.reduce_motion;
        let missing = app.tools.none_found();
        let paused = app
            .project
            .as_ref()
            .and_then(|project| project.read(cx).paused_summary(app.clock.offset()));
        let tools = tool_list(&app.tools, true, cx);
        let state = self.state.clone();
        page("settings", words::SETTINGS)
            .child(
                div()
                    .max_w(px(CONTENT_WIDTH))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_title(words::AGENT_TOOLS, &theme))
                    .when(missing, |section| {
                        section.child(banner(
                            Tone::Warning,
                            IconName::TriangleAlert,
                            words::NO_AGENT_TOOL,
                            Some(words::NEEDS_AGENT_TOOL.to_owned()),
                            &theme,
                        ))
                    })
                    .children(paused.map(|(title, body)| {
                        banner(Tone::Neutral, IconName::Clock, title, Some(body), &theme)
                    }))
                    .child(tools),
            )
            .child(
                div()
                    .max_w(px(CONTENT_WIDTH))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_title(words::ACCESSIBILITY, &theme))
                    .child(
                        card(&theme)
                            .px_4()
                            .py_3()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(words::REDUCE_MOTION),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(words::REDUCE_MOTION_HINT),
                                    ),
                            )
                            .child(
                                Switch::new(ids::REDUCE_MOTION)
                                    .checked(reduce)
                                    .accessibility_label(words::REDUCE_MOTION)
                                    .on_click(move |checked, _, cx| {
                                        let checked = *checked;
                                        state.update(cx, |state, cx| {
                                            state.set_reduce_motion(checked, cx);
                                        });
                                    }),
                            ),
                    ),
            )
    }
}
