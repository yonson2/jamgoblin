//! Welcome and the local tool checks.

use super::settings::{build_tools, tool_list};
use crate::studio::sprites::{self, Manifest, SpriteStore};
use crate::views::parts::{Tone, banner, section_title};
use crate::{ids, models::AppState, models::project::CharacterState, words};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, theme::Theme};
use gpui_kit::{
    App, Div, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
    div, img, prelude::FluentBuilder as _, px,
};
use std::sync::LazyLock;

pub(super) fn pec(size: f32, theme: &Theme) -> Div {
    static PEC: LazyLock<(std::sync::Arc<gpui_kit::RenderImage>, [f32; 4])> = LazyLock::new(|| {
        let manifest = Manifest::load();
        let pec = manifest.character("producer").expect("Pec is built in");
        let idle = pec
            .loop_spec(CharacterState::Idle)
            .expect("Pec's idle clip");
        let area = [idle.x, idle.y, idle.width, idle.height].map(|v| v / sprites::SPRITE);
        let pose = sprites::still("producer", idle, [256; 3]).expect("Pec's idle pose");
        (pose, area)
    });
    let (pose, area) = &*PEC;
    let [x, y, width, height] = area.map(|v| px(v * size));
    div()
        .size(px(size))
        .flex_none()
        .relative()
        .rounded_full()
        .bg(if theme.mode.is_dark() {
            theme.foreground
        } else {
            theme.secondary
        })
        .child(
            img(pose.clone())
                .absolute()
                .left(x)
                .top(y)
                .w(width)
                .h(height),
        )
}

#[derive(IntoElement)]
pub struct FirstRunView {
    pub state: Entity<AppState>,
}

impl RenderOnce for FirstRunView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let width = f32::from(window.viewport_size().width);
        let wide = width >= 780.;
        let intro = (width * 0.32).min(320.);
        let state = self.state.clone();
        let setup = build_tools(&self.state, false, window, cx);
        let tools = &self.state.read(cx).tools;
        let missing = tools.none_found();
        let installed = tools.tools.iter().any(|tool| tool.installed);
        let panel = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_title(words::AGENT_TOOLS_HERE, &theme))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(words::AGENT_TOOLS_TEXT),
            )
            .when(missing, |s| {
                s.child(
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
            .child(tool_list(tools, false, cx))
            .child(setup)
            .child(
                div().flex().child(
                    Button::new(ids::MAKE_NEW_GAME)
                        .primary()
                        .label(words::MAKE_NEW_GAME)
                        .when(!installed, |b| b.tooltip(words::NEEDS_AGENTS))
                        .disabled(!installed)
                        .on_click(move |_, _, cx| state.update(cx, AppState::new_game)),
                ),
            );
        let welcome = welcome(intro, wide, window, cx);
        div()
            .id(ids::FIRST_RUN)
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .p_6()
            .child(
                div()
                    .w_full()
                    .max_w(px(900.))
                    .flex_none()
                    .my_auto()
                    .flex()
                    .gap_6()
                    .when(wide, |d| d.gap_8().items_center())
                    .when(!wide, gpui_kit::Styled::flex_col)
                    .child(welcome)
                    .child(
                        div()
                            .min_w_0()
                            .when(wide, gpui_kit::Styled::flex_1)
                            .child(panel),
                    ),
            )
    }
}

// Use the Studio camera and idle anchors for the welcome illustration.
fn studio_preview(width: f32, window: &mut Window, cx: &mut App) -> Div {
    let scene = window.use_state(cx, |_, _| SpriteStore::new(Manifest::load()));
    let dark = cx.theme().mode.is_dark();
    scene.update(cx, |store, _| {
        let scale = width / f32::from(store.manifest.room.width);
        let mut room = div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(f32::from(store.manifest.room.height) * scale))
            .overflow_hidden()
            .rounded(px(18.))
            .children(
                store
                    .room(dark, window)
                    .iter()
                    .map(|layer| img(layer.clone()).absolute().size_full().rounded(px(18.))),
            );
        for spec in store.manifest.character.clone() {
            if let Some(idle) = spec.clip(CharacterState::Idle.as_str())
                && let Some(pose) = store.pose(&spec.id)
            {
                let [x, y, width, height] = spec.place(idle, spec.anchor).map(|v| px(v * scale));
                room = room.child(img(pose).absolute().left(x).top(y).w(width).h(height));
            }
        }
        room
    })
}

fn welcome(intro: f32, wide: bool, window: &mut Window, cx: &mut App) -> Div {
    let theme = cx.theme().clone();
    div()
        .flex()
        .flex_col()
        .gap_3()
        .when(wide, |d| {
            d.w(px(intro))
                .flex_none()
                .child(studio_preview(intro, window, cx))
        })
        .when(!wide, |d| d.child(pec(72., &theme)))
        .child(
            div()
                .text_size(px(30.))
                .line_height(px(36.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(words::WELCOME),
        )
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(24.))
                .text_color(theme.muted_foreground)
                .child(words::WELCOME_TEXT),
        )
}
