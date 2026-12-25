//! Before and now: two phones side by side with the same touches, and the way of the thing that
//! changed. The director keeps the new version or goes back.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, Corners, Div, Entity, EventEmitter, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder, Pixels, Render,
    RenderImage, Rgba, Role, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _,
    Window, canvas, div, fill, point, px, size,
};
use jg_protocol::PlayBuild;
use jg_protocol::jg_domain::note::time_text;
use jg_protocol::jg_domain::task::Department;
use jg_protocol::jg_domain::version::VersionState;

use crate::ids;
use crate::models::AppState;
use crate::models::compare::{CompareModel, Side, Source, Status};
use crate::models::project::{ProjectModel, version_title};
use crate::theme::{CREAM, INK, Look};
use crate::views::kit::motion::enter;
use crate::views::kit::{Ink, InkButton, Pose, Voice, crew, crew_at_work, framed, tag};
use crate::views::play::Choice;
use crate::views::stage::{body, corner, measure, notice, on_top, ratio, wide_body};
use crate::words;

const GOBLIN: f32 = 120.;
/// The way of the thing: the line, and the ink under it.
const LINE: f32 = 4.;
const UNDER: f32 = 7.;
/// The room from one point of the dotted way to the next one.
const DOTS: f32 = 10.;
/// A longer jump, as a part of the width of the picture, is not a way: the thing starts again there.
const JUMP: f32 = 0.25;

pub struct CompareView {
    state: Entity<AppState>,
    model: Entity<CompareModel>,
    /// The pictures of the last render. The window keeps them in the memory of the graphics card.
    drawn: [Option<Arc<RenderImage>>; 2],
    screen: Rc<Cell<Bounds<Pixels>>>,
}

impl EventEmitter<Choice> for CompareView {}

impl CompareView {
    pub fn new(
        state: Entity<AppState>,
        model: Entity<CompareModel>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        cx.observe_keystrokes(|view, event, _, cx| {
            let writes = event.context_stack.iter().any(|at| at.contains("Input"));
            let here = view.state.read(cx).screen == crate::views::Screen::Play;
            if here && !writes && event.keystroke.key == "escape" {
                cx.emit(Choice::Close);
            }
        })
        .detach();
        Self {
            state,
            model,
            drawn: [None, None],
            screen: Rc::default(),
        }
    }

    /// The director goes to another screen.
    pub fn pause(&self, cx: &mut App) {
        self.model.update(cx, CompareModel::pause);
    }

    fn drop_old_pictures(&mut self, window: &mut Window, cx: &App) {
        let model = self.model.read(cx);
        for (drawn, side) in self.drawn.iter_mut().zip([model.before(), model.now()]) {
            if drawn.as_ref().map(|old| old.id) != side.picture.as_ref().map(|new| new.id)
                && let Some(old) = std::mem::replace(drawn, side.picture.clone())
            {
                let _ = window.drop_image(old);
            }
        }
    }

    fn phone(&self, side: &Side, ways: Vec<AnyElement>, (width, height): (u32, u32)) -> Div {
        let wide = width > height;
        let radius = corner(f32::from(self.screen.get().size.width), wide);
        let screen = div()
            .relative()
            .h_full()
            .map(|screen| {
                if wide {
                    screen.w_full()
                } else {
                    screen.aspect_ratio(ratio(width, height))
                }
            })
            .rounded(px(radius))
            .bg(INK)
            .child(measure(&self.screen))
            .children(
                side.picture
                    .clone()
                    .map(|picture| framed(picture.into(), Corners::all(px(radius)))),
            );
        body(screen, radius).child(on_top().children(ways))
    }

    fn phones(&self, project: &ProjectModel, look: &Look, cx: &App) -> Div {
        let model = self.model.read(cx);
        let (before, now) = (model.before(), model.now());
        let picture = model.size();
        let old = |a: f32| way(&before.trail, picture, Rgba { a, ..CREAM }, true);
        let side = |side: &Side, voice: Voice, word: &'static str| {
            let version = project.version(side.version);
            div()
                .min_w_0()
                .pt(px(18.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(tag(word, voice, None, look))
                .children(version.map(|version| {
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(version_title(version))
                }))
                .when(side.over, |about| {
                    about.child(div().text_color(look.soft).child(words::RUN_IS_OVER))
                })
        };
        let who = project.version(now.version).and_then(|version| {
            let task = project.tasks().find(|task| Some(task.id) == version.task)?;
            Some(crew_at_work(task.department, GOBLIN, false, None))
        });
        let is_before = side(before, Voice::Before, words::BEFORE);
        let is_now = side(now, Voice::Director, words::NOW).items_start();
        let old_phone = self.phone(before, vec![old(1.)], picture);
        let trails = vec![old(0.6), way(&now.trail, picture, look.jam, false)];
        let new_phone = self.phone(now, trails, picture);
        if picture.0 > picture.1 {
            // Beside a wide screen there is no room for the words.
            let column = |words: Div, screen: Div| {
                let screen = wide_body(screen, picture).top();
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(words)
                    .child(div().flex_1().min_h_0().child(screen))
            };
            let who = who.map(|who| div().absolute().bottom_0().child(who));
            return div()
                .size_full()
                .flex()
                .gap(px(16.))
                .child(column(is_before.items_start(), old_phone))
                .child(column(is_now, new_phone).relative().children(who));
        }
        div()
            .size_full()
            .flex()
            .gap(px(16.))
            .child(is_before.flex_1().h_full().items_end().text_right())
            .child(old_phone)
            .child(new_phone)
            .child(is_now.flex_1().h_full().child(div().flex_1()).children(who))
    }

    /// What stands in front of the phones when there is nothing to compare yet.
    fn message(&self, project: &ProjectModel, look: &Look, cx: &Context<Self>) -> Option<Div> {
        let model = self.model.read(cx);
        let building = |side: &Side| match project.build(Some(side.version)) {
            Some(PlayBuild::Building { line }) => Some(line.clone().unwrap_or_default()),
            _ => None,
        };
        let now = model.now().version;
        let card = match model.status() {
            Status::Failed(reason) => notice(
                crew(Pose::PecStuck, 150., false),
                words::NOTHING_TO_SEE,
                None,
                reason.clone(),
                4,
                look,
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(
                        InkButton::new(ids::COMPARE_AGAIN, words::TRY_AGAIN)
                            .icon(Ink::Loop)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.model.update(cx, CompareModel::again);
                            })),
                    )
                    .child(
                        InkButton::new(ids::TRY_IT, words::TRY_IT)
                            .icon(Ink::Play)
                            .jam()
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Choice::Try(now)))),
                    ),
            ),
            Status::Waits => {
                let line = building(model.before()).or_else(|| building(model.now()))?;
                notice(
                    crew_at_work(Department::Code, 150., false, None),
                    words::GOBLINS_FETCH,
                    Some(words::GOBLINS_BUILD_TEXT.to_owned()),
                    line,
                    1,
                    look,
                )
            }
            _ => return None,
        };
        Some(
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(enter(ids::STAGE_MESSAGE, 0, div().child(card))),
        )
    }

    /// What the two games do, and the decision.
    fn bar(&self, project: &ProjectModel, look: &Look, cx: &Context<Self>) -> Div {
        let model = self.model.read(cx);
        let status = model.status().clone();
        let (before, now) = (model.before().version, model.now().version);
        let also = project.also_leave(before, now);
        let run = model.part().map(|part| match part.source {
            Source::Nobody => words::NOBODY_PLAYS.to_owned(),
            Source::Director => format!(
                "{} {} {} {}",
                words::YOUR_RUN_FROM,
                time_text(part.from),
                words::TO,
                time_text(part.to)
            ),
        });
        let decides = project
            .version(now)
            .is_some_and(|version| version.state == VersionState::New);
        let more = if decides && !also.is_empty() {
            let names: Vec<_> = also.into_iter().map(version_title).collect();
            Some(format!("{} {}", words::ALSO_LEAVE, names.join(", ")))
        } else {
            run
        };
        let plays = status == Status::Plays;
        let stands = matches!(status, Status::Plays | Status::Paused);
        div()
            .flex_none()
            .h(px(54.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                InkButton::new(
                    ids::COMPARE_PLAY,
                    if plays { words::PAUSE } else { words::PLAY },
                )
                .round(if plays { Ink::Pause } else { Ink::Play })
                .disabled(!stands)
                .on_click(cx.listener(|view, _, _, cx| {
                    view.model.update(cx, |model, cx| {
                        if *model.status() == Status::Plays {
                            model.pause(cx);
                        } else {
                            model.play(cx);
                        }
                    });
                })),
            )
            .child(
                InkButton::new(ids::COMPARE_AGAIN, words::PLAY_AGAIN)
                    .round(Ink::Loop)
                    .disabled(!stands && status != Status::Done)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.model.update(cx, CompareModel::again);
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .line_height(px(19.))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .child(words::SAME_TOUCHES),
                    )
                    .children(more.map(|more| {
                        div()
                            .text_size(px(14.))
                            .text_color(look.soft)
                            .line_clamp(2)
                            .child(more)
                    })),
            )
            .when(decides, |bar| {
                bar.child(
                    InkButton::new(ids::GO_BACK, words::GO_BACK)
                        .icon(Ink::Undo)
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(Choice::GoBack(now)))),
                )
                .child(
                    InkButton::new(ids::KEEP_IT, words::KEEP_IT)
                        .icon(Ink::Check)
                        .jam()
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(Choice::Keep(now)))),
                )
            })
    }
}

/// The way of a thing through the picture.
fn way(trail: &[(i32, i32)], (width, height): (u32, u32), colour: Rgba, dots: bool) -> AnyElement {
    #[expect(clippy::cast_precision_loss, reason = "a place on the screen")]
    let trail: Vec<(f32, f32)> = trail
        .iter()
        .map(|(x, y)| (*x as f32 / width as f32, *y as f32 / height as f32))
        .collect();
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let ink = Rgba {
                a: colour.a * 0.5,
                ..INK
            };
            let place = |(x, y): &(f32, f32)| {
                point(
                    bounds.origin.x + bounds.size.width * *x,
                    bounds.origin.y + bounds.size.height * *y,
                )
            };
            let far = |a: gpui_kit::Point<Pixels>, b: gpui_kit::Point<Pixels>| {
                f32::from(a.x - b.x).hypot(f32::from(a.y - b.y))
            };
            let jump = f32::from(bounds.size.width) * JUMP;
            if dots {
                let mut last = None;
                for at in trail.iter().map(place) {
                    if last.is_some_and(|last| far(last, at) < DOTS) {
                        continue;
                    }
                    last = Some(at);
                    for (wide, colour) in [(UNDER, ink), (LINE + 1., colour)] {
                        let dot = Bounds::centered_at(at, size(px(wide), px(wide)));
                        window.paint_quad(fill(dot, colour).corner_radii(px(wide / 2.)));
                    }
                }
                return;
            }
            for (wide, colour) in [(UNDER, ink), (LINE, colour)] {
                let mut path = PathBuilder::stroke(px(wide));
                let mut last = None;
                for at in trail.iter().map(place) {
                    if last.is_some_and(|last| far(last, at) < jump) {
                        path.line_to(at);
                    } else {
                        path.move_to(at);
                    }
                    last = Some(at);
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, colour);
                }
            }
        },
    )
    .absolute()
    .size_full()
    .into_any_element()
}

impl Render for CompareView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if *self.model.read(cx).status() == Status::Plays {
            self.model.update(cx, |model, _| model.tick(Instant::now()));
            window.request_animation_frame();
        }
        self.drop_old_pictures(window, cx);
        let look = Look::of(cx);
        let Some(project) = self.state.read(cx).project.clone() else {
            return div();
        };
        let message = self.message(project.read(cx), &look, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .id(ids::COMPARE)
                    .role(Role::Group)
                    .test_support()
                    .aria_label(words::SAME_TOUCHES)
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(self.phones(project.read(cx), &look, cx))
                    .children(message)
                    .child(
                        div().absolute().top_0().right_0().child(
                            InkButton::new(ids::COMPARE_CLOSE, words::CLOSE)
                                .icon_only(Ink::Close)
                                .quiet()
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(Choice::Close))),
                        ),
                    ),
            )
            .child(self.bar(project.read(cx), &look, cx))
    }
}
