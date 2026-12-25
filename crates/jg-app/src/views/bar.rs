//! The bar on top of a game: its name, who works now, Play, Parts and Goblins, what waits for the director,
//! and the ways out.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, Div, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _,
    Window, div, px,
};

use jg_protocol::PlayBuild;

use super::Screen;
use super::director::{Controls, WebBuild};
use super::kit::motion::enter;
use super::kit::{Ink, InkButton, choice, choices, title, top_bar};
use super::status;
use crate::models::AppState;
use crate::models::project::{NeedsYou, ProjectModel};
use crate::theme::Look;
use crate::{ids, words};

/// A window with less room shows less in the bar.
const WIDE: f32 = 1150.;

pub fn bar(
    state: &Entity<AppState>,
    here: Screen,
    controls: &Controls,
    to_waits: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    look: &Look,
    window: &Window,
    cx: &App,
) -> Div {
    let wide = f32::from(window.viewport_size().width) >= WIDE;
    let go = |screen: Screen| {
        let state = state.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| state.show(screen, cx));
        }
    };
    let web = matches!(controls.build, WebBuild::Ready(_))
        .then(|| controls.play.clone())
        .flatten();
    let app = state.read(cx);
    let project = app.project.as_ref();
    let waits = match app.waits(cx) {
        0 => None,
        1 => Some(format!("1 {}", words::THING_WAITS)),
        count => Some(format!("{count} {}", words::THINGS_WAIT)),
    };
    let part_waits = project.is_some_and(|project| {
        let items = project.read(cx).needs_you();
        items
            .iter()
            .any(|item| matches!(item, NeedsYou::Blocked(_)))
    });
    let calm = wide && waits.is_none() && !part_waits && !is_broken(app, cx);
    let calm = calm.then(|| {
        div()
            .text_size(px(14.))
            .text_color(look.soft)
            .child(words::NOTHING_WAITS)
    });
    let word = |id: &'static str, label: &'static str, screen: Screen| {
        choice(id, label, here == screen, look).on_click(go(screen))
    };
    top_bar(window)
        .child(
            InkButton::new(ids::TO_SHELF, words::YOUR_GAMES)
                .icon_only(Ink::Shelf)
                .on_click(go(Screen::Shelf)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .children(project.map(|project| name(project.read(cx), state, look, cx))),
        )
        .child(
            div()
                .relative()
                .child(choices(
                    [
                        word(ids::TAB_PLAY, words::PLAY, Screen::Play),
                        word(ids::TAB_PARTS, words::PARTS, Screen::Parts),
                        word(ids::TAB_GOBLINS, words::GOBLINS, Screen::Goblins),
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
                .items_center()
                .justify_end()
                .gap(px(14.))
                .children(calm)
                .children(waits.map(|waits| {
                    let show = InkButton::new(ids::TO_WAITS, waits)
                        .jam()
                        .on_click(to_waits);
                    enter("waits", 0, div().child(show))
                }))
                .children(web.map(|play| {
                    let button = InkButton::new(ids::STAGE_WEB, words::PLAY_WEB);
                    let button = if wide {
                        button.icon(Ink::Share)
                    } else {
                        button.icon_only(Ink::Share)
                    };
                    button.on_click(move |_, _, cx| play((), cx))
                }))
                .child(
                    InkButton::new("play-settings", words::SETTINGS)
                        .icon_only(Ink::Gear)
                        .on_click(go(Screen::Settings)),
                ),
        )
}

/// The name of the game, and who works on it now. A click shows what they do.
fn name(
    project: &ProjectModel,
    state: &Entity<AppState>,
    look: &Look,
    cx: &App,
) -> impl IntoElement + use<> {
    let works = status::works(project, &state.read(cx).clock);
    let (state, field) = (state.clone(), look.field);
    let says = works.as_deref().unwrap_or(words::NOBODY_WORKS_NOW);
    div()
        .id(ids::WHO_WORKS)
        .role(Role::Status)
        .test_support()
        .aria_label(says.to_owned())
        .max_w_full()
        .px(px(8.))
        .rounded(px(11.))
        .cursor_pointer()
        .hover(move |style| style.bg(field))
        // The bar is the title bar, which moves the window.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(move |_, _, cx| state.update(cx, |state, cx| state.show_job(None, cx)))
        .child(
            title(project.title().to_owned(), 22.)
                .line_height(px(27.))
                .truncate(),
        )
        .child(status::line(works, look))
}

/// The stage asks the director what to do.
fn is_broken(app: &AppState, cx: &App) -> bool {
    app.project.as_ref().is_some_and(|project| {
        let build = &project.read(cx).play_build;
        matches!(build, Some(PlayBuild::Failed { .. }))
    })
}
