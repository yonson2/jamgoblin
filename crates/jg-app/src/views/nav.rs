//! The sidebar: Studio, Chat, Needs you (with a count), Tasks, Assets, Usage rights, and
//! Settings at the bottom.

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Icon;
use gpui_kit::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
    div, prelude::FluentBuilder as _, px,
};

use crate::ids;
use crate::models::AppState;
use crate::views::Screen;

pub const WIDTH: f32 = 184.;

#[derive(IntoElement)]
pub struct Nav {
    pub state: Entity<AppState>,
    pub current: Screen,
    pub needs_you: usize,
    pub title: SharedString,
}

fn icon(screen: Screen) -> IconName {
    match screen {
        Screen::Studio | Screen::Department(_) => IconName::House,
        Screen::Chat => IconName::MessageSquare,
        Screen::NeedsYou => IconName::Inbox,
        Screen::Tasks => IconName::SquareKanban,
        Screen::Assets => IconName::Image,
        Screen::Rights => IconName::ShieldCheck,
        Screen::Settings => IconName::Settings,
    }
}

impl Nav {
    fn entry(&self, screen: Screen, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let selected = self.current == screen
            || (screen == Screen::Studio && matches!(self.current, Screen::Department(_)));
        let state = self.state.clone();
        div()
            .id(SharedString::from(ids::nav(&screen.id())))
            .role(Role::Button)
            .test_support()
            .aria_label(screen.title())
            .flex()
            .items_center()
            .gap_2p5()
            .px_2p5()
            .h(px(32.))
            .rounded_md()
            .cursor_pointer()
            .hover(|style| style.bg(theme.sidebar_accent))
            .on_click(move |_, _, cx| state.update(cx, |state, cx| state.show(screen, cx)))
            .when(selected, |entry| {
                entry
                    .bg(theme.sidebar_accent)
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .child(
                Icon::new(icon(screen))
                    .size(px(16.))
                    .text_color(if selected {
                        theme.sidebar_foreground
                    } else {
                        theme.muted_foreground
                    }),
            )
            .child(div().flex_1().min_w_0().child(screen.title()))
            .when(screen == Screen::NeedsYou && self.needs_you > 0, |entry| {
                let count = self.needs_you.to_string();
                entry.child(
                    div()
                        .id(ids::NEEDS_YOU_COUNT)
                        .test_support()
                        .aria_label(count.clone())
                        .min_w(px(20.))
                        .px_1p5()
                        .rounded_full()
                        .text_xs()
                        .text_center()
                        .font_weight(FontWeight::SEMIBOLD)
                        .bg(theme.danger)
                        .text_color(theme.danger_foreground)
                        .child(count),
                )
            })
    }
}

impl RenderOnce for Nav {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let mut list = div().flex_1().flex().flex_col().gap_0p5();
        for screen in Screen::NAV {
            if screen != Screen::Settings {
                list = list.child(self.entry(screen, cx));
            }
        }
        div()
            .w(px(WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .px_3()
            .py_4()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .text_color(theme.sidebar_foreground)
            .child(
                div()
                    .px_2p5()
                    .pb_4()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(self.title.clone()),
            )
            .child(list)
            .child(self.entry(Screen::Settings, cx))
    }
}
