//! The sidebar: Studio, Chat, Needs you (with a count), Tasks, Assets, Usage rights, Settings.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
    div, prelude::FluentBuilder as _, px,
};

use crate::ids;
use crate::models::AppState;
use crate::views::Screen;

pub const WIDTH: f32 = 200.;

#[derive(IntoElement)]
pub struct Nav {
    pub state: Entity<AppState>,
    pub current: Screen,
    pub needs_you: usize,
    pub title: SharedString,
}

impl RenderOnce for Nav {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let mut list = div().flex().flex_col().gap_1().child(
            div()
                .px_3()
                .pb_3()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(self.title),
        );
        for screen in Screen::NAV {
            let selected = self.current == screen
                || (screen == Screen::Studio && matches!(self.current, Screen::Department(_)));
            let state = self.state.clone();
            let mut entry = div()
                .id(SharedString::from(ids::nav(&screen.id())))
                .role(Role::Button)
                .test_support()
                .aria_label(screen.title())
                .flex()
                .justify_between()
                .items_center()
                .px_3()
                .py_1p5()
                .rounded_md()
                .cursor_pointer()
                .hover(|style| style.bg(theme.sidebar_accent))
                .on_click(move |_, _, cx| state.update(cx, |state, cx| state.show(screen, cx)))
                .child(screen.title());
            if selected {
                entry = entry
                    .bg(theme.sidebar_accent)
                    .font_weight(FontWeight::SEMIBOLD);
            }
            if screen == Screen::NeedsYou {
                let count = self.needs_you.to_string();
                entry = entry.child(
                    div()
                        .id(ids::NEEDS_YOU_COUNT)
                        .test_support()
                        .aria_label(count.clone())
                        .px_2()
                        .rounded_full()
                        .text_xs()
                        .when(self.needs_you > 0, |badge| {
                            badge.bg(theme.danger).text_color(theme.danger_foreground)
                        })
                        .child(count),
                );
            }
            list = list.child(entry);
        }
        div()
            .w(px(WIDTH))
            .h_full()
            .flex_none()
            .p_3()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .text_color(theme.sidebar_foreground)
            .child(list)
    }
}
