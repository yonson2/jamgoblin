//! The bar on top of a game: its name, Play and Parts, and the ways out.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{App, ClickEvent, Div, Entity, ParentElement as _, Styled as _, Window, div, px};

use super::Screen;
use super::director::{Controls, WebBuild};
use super::kit::{Ink, InkButton, choice, choices, title};
use crate::models::AppState;
use crate::models::project::NeedsYou;
use crate::theme::Look;
use crate::{ids, words};

pub fn bar(
    state: &Entity<AppState>,
    name: String,
    here: Screen,
    controls: &Controls,
    look: &Look,
    cx: &App,
) -> Div {
    let go = |screen: Screen| {
        let state = state.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| state.show(screen, cx));
        }
    };
    let web = matches!(controls.build, WebBuild::Ready(_))
        .then(|| controls.play.clone())
        .flatten();
    let project = state.read(cx).project.as_ref();
    let part_waits = project.is_some_and(|project| {
        let items = project.read(cx).needs_you();
        items
            .iter()
            .any(|item| matches!(item, NeedsYou::Blocked(_)))
    });
    let word = |id: &'static str, label: &'static str, screen: Screen| {
        choice(id, label, here == screen, look).on_click(go(screen))
    };
    div()
        .flex_none()
        .h(px(70.))
        .px(px(24.))
        .flex()
        .items_center()
        .gap(px(14.))
        .child(
            InkButton::new(ids::TO_SHELF, words::YOUR_GAMES)
                .icon_only(Ink::Shelf)
                .on_click(go(Screen::Shelf)),
        )
        .child(
            title(name, 25.)
                .line_height(px(34.))
                .flex_1()
                .min_w_0()
                .truncate(),
        )
        .child(
            div()
                .relative()
                .child(choices(
                    [
                        word(ids::TAB_PLAY, words::PLAY, Screen::Play),
                        word(ids::TAB_PARTS, words::PARTS, Screen::Parts),
                    ],
                    look,
                ))
                .when(part_waits, |tabs| {
                    tabs.child(
                        div()
                            .absolute()
                            .top(px(-3.))
                            .right(px(-3.))
                            .size(px(16.))
                            .rounded_full()
                            .border(px(2.5))
                            .border_color(look.line)
                            .bg(look.jam),
                    )
                }),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .justify_end()
                .gap(px(14.))
                .children(web.map(|play| {
                    InkButton::new(ids::STAGE_WEB, words::PLAY_WEB)
                        .icon(Ink::Share)
                        .on_click(move |_, _, cx| play((), cx))
                }))
                .child(
                    InkButton::new("play-settings", words::SETTINGS)
                        .icon_only(Ink::Gear)
                        .on_click(go(Screen::Settings)),
                ),
        )
}
