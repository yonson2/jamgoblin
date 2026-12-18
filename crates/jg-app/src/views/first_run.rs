//! First run: the producer, the welcome text, the tool check and "Make a new game" (disabled
//! in M1).

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::{
    App, Entity, FontWeight, Image, ImageFormat, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, img, prelude::FluentBuilder as _, px,
};

use crate::assets::Studio;
use crate::ids;
use crate::models::AppState;
use crate::views::parts::{Tone, banner, section_title};
use crate::views::settings::tool_list;
use crate::words;

/// The producer's first idle frame greets the director.
const PRODUCER: &str = "producer/idle/00.png";
const TOP: f32 = 48.;

#[derive(IntoElement)]
pub struct FirstRunView {
    pub state: Entity<AppState>,
}

impl RenderOnce for FirstRunView {
    #[allow(clippy::too_many_lines, reason = "one element tree")]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let tools = &self.state.read(cx).tools;
        let missing = tools.none_found();
        let list = tool_list(tools, false, cx);
        let producer = Studio::get(PRODUCER)
            .map(|file| Arc::new(Image::from_bytes(ImageFormat::Png, file.data.into_owned())));
        let column = div()
            .id(ids::FIRST_RUN)
            .w_full()
            .max_w(px(520.))
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    // The figure stands on a disc, cream on the dark page so its outline shows.
                    .children(producer.map(|image| {
                        div()
                            .size(px(88.))
                            .flex_none()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if theme.mode.is_dark() {
                                theme.foreground
                            } else {
                                theme.secondary
                            })
                            .child(img(image).size(px(72.)))
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(28.))
                                    .line_height(px(34.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(words::WELCOME),
                            )
                            .child(
                                // Narrow enough that the last line is not one word.
                                div()
                                    .max_w(px(360.))
                                    .text_color(theme.muted_foreground)
                                    .child(words::WELCOME_TEXT),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_title(words::AGENT_TOOLS_HERE, &theme))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(words::AGENT_TOOLS_TEXT),
                    )
                    .when(missing, |section| {
                        section.child(
                            banner(
                                Tone::Warning,
                                IconName::TriangleAlert,
                                words::NO_AGENT_TOOL,
                                Some(words::NEEDS_AGENT_TOOL.to_owned()),
                                &theme,
                            )
                            .id(ids::NEEDS_AGENT_TOOL)
                            .role(Role::Alert)
                            .test_support()
                            .aria_label(words::NEEDS_AGENT_TOOL),
                        )
                    })
                    .child(list)
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(words::API_KEY_LATER),
                    ),
            );
        div()
            .size_full()
            .flex()
            .justify_center()
            .p_6()
            // A fixed top, so nothing moves when a tool is installed.
            .pt(px(TOP))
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
