//! Compact project navigation. The studio shows the project name in its header.

use std::sync::{Arc, LazyLock};

use gpui_kit::assets::IconName;
use gpui_kit::base::Button;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderImage,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _,
    Window, div, img, prelude::FluentBuilder as _, px,
};

use crate::ids;
use crate::models::AppState;
use crate::studio::sprites::decode_png;
use crate::views::Screen;

pub const WIDTH: f32 = 96.;

static JAR: LazyLock<Arc<RenderImage>> =
    LazyLock::new(|| decode_png(include_bytes!("../../assets/jar.png")).expect("built-in jam jar"));

#[derive(IntoElement)]
pub struct Nav {
    pub state: Entity<AppState>,
    pub current: Screen,
    pub needs_you: usize,
    pub title: SharedString,
}

fn icon(screen: Screen) -> IconName {
    match screen {
        Screen::Play | Screen::Shelf | Screen::NewGame => IconName::Play,
        Screen::Studio | Screen::Department(_) => IconName::House,
        Screen::Chat => IconName::MessageSquare,
        Screen::NeedsYou => IconName::Inbox,
        Screen::Tasks => IconName::SquareKanban,
        Screen::Assets | Screen::Parts => IconName::Image,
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
        Button::new(SharedString::from(ids::nav(&screen.id())))
            .accessibility_label(screen.title())
            .relative()
            .flex_col()
            .gap(px(5.))
            .w_full()
            .h(px(59.))
            .min_h(px(44.))
            .text_size(px(11.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.muted_foreground)
            .rounded(px(13.))
            .cursor_pointer()
            .hover(|style| style.bg(theme.sidebar_accent))
            .focus_visible(|style| style.border_2().border_color(theme.primary))
            .on_click(move |_, _, cx| state.update(cx, |state, cx| state.show(screen, cx)))
            .when(selected, |entry| {
                entry.bg(theme.sidebar_accent).text_color(theme.primary)
            })
            .child(Icon::new(icon(screen)).size(px(20.)))
            .child(screen.title())
            .when(screen == Screen::NeedsYou && self.needs_you > 0, |entry| {
                let count = self.needs_you.to_string();
                entry.child(
                    div()
                        .id(ids::NEEDS_YOU_COUNT)
                        .test_support()
                        .aria_label(count.clone())
                        .absolute()
                        .top(px(2.))
                        .right(px(8.))
                        .min_w(px(17.))
                        .px_1()
                        .line_height(px(17.))
                        .rounded_full()
                        .text_center()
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
        let mut list = div().flex_1().min_h(px(284.)).flex().flex_col().gap_1();
        list = list.child(self.entry(Screen::Play, cx));
        for screen in Screen::NAV {
            if screen != Screen::Settings {
                list = list.child(self.entry(screen, cx));
            }
        }
        div()
            .id("project-nav")
            .w(px(WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .px_2()
            .pb_3()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .text_color(theme.sidebar_foreground)
            .child(
                div()
                    .flex_none()
                    .h(px(64.))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .items_center()
                    .gap_1()
                    .child(img(JAR.clone()).size(px(if self.current == Screen::Studio {
                        38.
                    } else {
                        30.
                    })))
                    .when(self.current != Screen::Studio, |brand| {
                        brand.child(
                            div()
                                .max_w_full()
                                .text_xs()
                                .truncate()
                                .child(self.title.clone()),
                        )
                    }),
            )
            .child(list)
            .child(self.entry(Screen::Settings, cx))
    }
}
