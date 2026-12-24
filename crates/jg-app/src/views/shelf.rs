//! The first screen: one jar for each game, and an empty jar for a new one.

use std::time::Duration;

use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Task,
    Window, div, px,
};

use crate::ids;
use crate::models::AppState;
use crate::models::project::short_title;
use crate::models::shelf::Game;
use crate::theme::{FONT, Look};
use crate::views::Screen;
use crate::views::kit::motion::{Glide, enter, fade, part};
use crate::views::kit::{
    Ink, InkButton, Pose, Voice, crew, crew_at_work, game_jar, game_look, game_name, shelf, tag,
    title, wall_paper,
};
use crate::words;

const SIDE: f32 = 62.;
const GAP: f32 = 26.;
const PLANK: f32 = 58.;
const LIGHTS: f32 = if cfg!(target_os = "macos") { 18. } else { 0. };
const FLOOR: f32 = 62.;
/// How often a goblin moves.
const BEAT: Duration = Duration::from_millis(310);

pub struct ShelfView {
    state: Entity<AppState>,
    beat: Task<()>,
}

/// The sizes for the height of the window.
struct Sizes {
    jar: f32,
    /// From the top of the plank to the bottom of the window.
    low: f32,
    goblin: f32,
    title: f32,
}

impl Sizes {
    fn of(height: f32) -> Self {
        Self {
            jar: (height * 0.295).clamp(172., 260.),
            low: (height * 0.366).clamp(212., 330.),
            goblin: (height * 0.178).clamp(100., 160.),
            title: (height * 0.08).clamp(48., 70.),
        }
    }
}

impl ShelfView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            beat: Task::ready(()),
        }
    }

    fn jar(&self, index: usize, game: &Game, news: u32, sizes: &Sizes, look: &Look) -> Div {
        let width = sizes.jar;
        let unit = width / 240.;
        let name = game.glance.title.clone();
        let (cloth, place) = game_look(&name, &game.glance.colours);
        let inside = game.picture.clone().map_or(place, Into::into);
        let (state, path) = (self.state.clone(), game.path.clone());
        let line = line(game, news);
        div()
            .flex_none()
            .w(px(width))
            .child(
                jar_button(ids::jar(index), format!("{name}. {line}"), look)
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, cx| state.play_game(path.clone(), cx));
                    })
                    .child(
                        game_jar(Some(cloth), Some(inside), width, look)
                            .child(
                                game_name(name, 23. * unit)
                                    .absolute()
                                    .left(px(34. * unit))
                                    .right(px(34. * unit))
                                    .bottom(px(38. * unit)),
                            )
                            .when(news > 0, |jar| {
                                jar.child(
                                    tag(
                                        format!("{news} {}", words::NEW),
                                        Voice::Director,
                                        None,
                                        look,
                                    )
                                    .absolute()
                                    .right(px(4.))
                                    .top(px(74. * unit)),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .mt(px(4.))
                    .text_center()
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(line),
            )
    }

    fn new_jar(&self, sizes: &Sizes, look: &Look) -> Div {
        let state = self.state.clone();
        div().flex_none().w(px(sizes.jar)).child(
            jar_button(ids::NEW_JAR.to_owned(), words::NEW_GAME.to_owned(), look)
                .on_click(move |_, _, cx| state.update(cx, AppState::new_game))
                .child(
                    game_jar(None, None, sizes.jar, look).child(
                        title(words::NEW_GAME, sizes.jar * 0.1)
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(px(sizes.jar * 0.19))
                            .text_center(),
                    ),
                ),
        )
    }

    fn head(&self, news: &[u32], sizes: &Sizes, look: &Look, cx: &App) -> Div {
        let state = self.state.read(cx);
        let games = &state.shelf.games;
        let newest = news.iter().position(|news| *news > 0);
        let waits = games.iter().position(|game| game.glance.waits > 0);
        let line = match (newest, waits) {
            _ if games.is_empty() => words::SHELF_EMPTY.to_owned(),
            (Some(index), _) if news[index] == 1 => {
                format!("{} {}", games[index].glance.title, words::HAS_NEW)
            }
            (Some(index), _) => format!("{} {}", games[index].glance.title, words::HAS_NEWS),
            (None, Some(index)) => {
                format!("{} {}", games[index].glance.title, words::WAITS_FOR_YOU)
            }
            (None, None) => words::SHELF_TEXT.to_owned(),
        };
        let play = games.get(newest.or(waits).unwrap_or(0)).map(|game| {
            let (state, path) = (self.state.clone(), game.path.clone());
            InkButton::new(
                ids::PLAY_NEWEST,
                format!("{} {}", words::PLAY, game.glance.title),
            )
            .icon(Ink::Play)
            .jam()
            .big()
            .on_click(move |_, _, cx| {
                state.update(cx, |state, cx| state.play_game(path.clone(), cx));
            })
        });
        div()
            .flex()
            .items_end()
            .justify_between()
            .gap(px(24.))
            .child(
                div()
                    .min_w_0()
                    .child(title(words::YOUR_GAMES, sizes.title))
                    .child(
                        div()
                            .mt(px(8.))
                            .text_size(px(18.))
                            .line_height(px(24.))
                            .text_color(look.soft)
                            .child(line),
                    ),
            )
            .children(play)
    }
}

/// What the plank says under a jar.
fn line(game: &Game, news: u32) -> &'static str {
    let glance = &game.glance;
    if glance.waits > 0 {
        words::WAITS
    } else if news > 0 {
        words::NEW_VERSION
    } else if glance.works_on.is_some() {
        words::GOBLINS_WORK
    } else if glance.versions == 0 {
        words::NO_VERSION
    } else {
        words::READY_TO_PLAY
    }
}

fn jar_button(id: String, label: String, look: &Look) -> Button {
    let focus = look.jam_text;
    Button::new(SharedString::from(id))
        .accessibility_label(label)
        .relative()
        .block()
        .border_3()
        .border_color(gpui_kit::transparent_black())
        .rounded(px(24.))
        .cursor_pointer()
        .hover(|style| style.top(px(-5.)))
        .active(|style| style.top(px(0.)))
        .focus_visible(move |style| style.border_color(focus))
}

impl Render for ShelfView {
    #[expect(
        clippy::too_many_lines,
        reason = "one picture, from the wall to the front"
    )]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let view = window.viewport_size();
        let (wide, sizes) = (f32::from(view.width), Sizes::of(f32::from(view.height)));
        let state = self.state.read(cx);
        let still = state.settings.reduce_motion || state.clock.is_pinned();
        let ms = (!still).then(|| state.clock.ms());
        let games = &state.shelf.games;
        let news: Vec<u32> = games
            .iter()
            .map(|game| {
                let played = state.settings.versions_played(&game.path);
                game.glance.versions.saturating_sub(played)
            })
            .collect();
        let works = games.iter().any(|game| game.glance.works_on.is_some());
        let jars = games
            .iter()
            .zip(&news)
            .enumerate()
            .map(|(index, (game, news))| {
                let id = SharedString::from(game.path.display().to_string());
                let order = u8::try_from(index.min(8)).unwrap_or(0);
                let jar = self.jar(index, game, *news, &sizes, &look);
                Glide::new(id.clone(), enter(id, order, jar))
            })
            .collect::<Vec<_>>();
        // They stand in front of the shelf, each one under its game.
        let step = sizes.jar + GAP;
        let goblins = games.iter().enumerate().filter_map(|(index, game)| {
            let (who, what) = game.glance.works_on.clone()?;
            let place = u16::try_from(index).ok()?;
            let left = SIDE + 44. + f32::from(place) * step;
            (left + step < wide)
                .then(|| {
                    div()
                        .absolute()
                        .left(px(left))
                        .bottom(px(FLOOR - 14.))
                        .flex()
                        .items_end()
                        .child(crew_at_work(who, sizes.goblin, false, ms))
                        .child(
                            tag(short_title(who, &what), Voice::Goblin, Some(16.), &look)
                                .mb(px(sizes.goblin * 0.55))
                                .max_w(px(step - 100.)),
                        )
                })
                .map(|goblin| fade(("goblin", index), 4, goblin))
        });
        let count = u16::try_from(games.len()).unwrap_or(u16::MAX);
        // Pec sits on the plank, with the legs in front of it.
        let pec = sizes.low * 0.86;
        let room = SIDE + (f32::from(count) + 1.) * step + pec * 0.8 < wide;
        let (settings, head) = (self.state.clone(), self.head(&news, &sizes, &look, cx));
        self.beat = if works && !still {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(BEAT).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
        } else {
            Task::ready(())
        };
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(look.wall)
            .text_color(look.text)
            .text_size(px(15.))
            .line_height(px(21.))
            .font_family(FONT)
            .font_weight(FontWeight::MEDIUM)
            .child(wall_paper(&look))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(FLOOR))
                    .border_t_3()
                    .border_color(look.line)
                    .bg(look.wood_2),
            )
            .child(
                shelf(PLANK, true, &look)
                    .absolute()
                    .left_0()
                    .bottom(px(sizes.low - PLANK)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(SIDE + 10.))
                    .right(px(112.))
                    // Under the buttons of the window.
                    .top(px(sizes.title * 0.8 + LIGHTS))
                    .child(part(0, head, cx)),
            )
            .child(
                div()
                    .id("jars")
                    .absolute()
                    .left_0()
                    .right_0()
                    // The line of each jar is on the plank.
                    .bottom(px(sizes.low - 44.))
                    .px(px(SIDE))
                    .flex()
                    .gap(px(GAP))
                    .overflow_x_scroll()
                    .pt(px(8.))
                    .children(jars)
                    .child(Glide::new(
                        "new",
                        enter("new", 2, self.new_jar(&sizes, &look)),
                    )),
            )
            .when(room, |wall| {
                wall.child(
                    crew(Pose::PecSit, pec, false)
                        .absolute()
                        .right(px(34.))
                        .bottom(px(sizes.low - pec * 0.47)),
                )
            })
            .children(goblins)
            .child(
                div().absolute().right(px(24.)).top(px(16.)).child(
                    InkButton::new(ids::TO_SETTINGS, words::SETTINGS)
                        .icon_only(Ink::Gear)
                        .on_click(move |_, _, cx| {
                            settings.update(cx, |state, cx| state.show(Screen::Settings, cx));
                        }),
                ),
            )
    }
}
