//! The game on its stage: a phone that the director plays with the mouse, what the stage says when
//! there is no game, and the bar to go back in the run.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Corners, Div, Entity, FocusHandle,
    FontWeight, Image, ImageFormat, ImageSource, Img, InteractiveElement as _, IntoElement,
    KeyDownEvent, KeyUpEvent, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent,
    ParentElement as _, Pixels, Point, Render, RenderImage, Rgba, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, TestSupportExt as _, Window, canvas, div,
    px, relative, rgb,
};
use jg_protocol::PlayBuild;
use jg_protocol::jg_domain::event::Role as RunRole;
use jg_protocol::jg_domain::note::{STEPS, time_text};
use jg_protocol::jg_domain::snapshot::RunState;
use jg_protocol::jg_domain::task::Department;
use jg_stage::Phase;

use crate::ids;
use crate::models::project::{ProjectModel, short_title};
use crate::models::stage::{Problem, StageModel, Status};
use crate::models::{AppState, Connection};
use crate::theme::{CREAM, INK, Look};
use crate::views::Screen;
use crate::views::first_minutes;
use crate::views::kit::motion::{enter, fade};
use crate::views::kit::{
    Fit, Ink, InkButton, Pose, Voice, card, crew, crew_at_work, fit, framed, game_look, tag, title,
};
use crate::views::point::{self, PointView};
use crate::words;

/// The body of the phone, the same by day and by night.
const PHONE: u32 = 0x0014_060a;
const PHONE_EDGE: u32 = 0x006d_3b46;
/// The phone around the picture: its body and its edge.
const BODY: f32 = 9.;
const EDGE: f32 = 3.;
/// The corners of the picture, as a part of its width, and in points before the first layout.
const ROUND: f32 = 0.15;
const RADIUS: f32 = 34.;
/// The corners of a wide screen.
const WIDE_RADIUS: f32 = 12.;
/// The cards on top of a wide screen: their width, and the room to its edge.
const ON_SCREEN: f32 = 300.;
const MARGIN: f32 = 14.;
const SIDE: f32 = 214.;
const GOBLIN: f32 = 150.;
/// A goblin beside its thing, in the picture.
const SMALL_GOBLIN: f32 = 84.;
/// How often a goblin moves while no game plays.
const BEAT: Duration = Duration::from_millis(310);
const FINGER: f32 = 44.;

pub struct StageView {
    state: Entity<AppState>,
    model: Entity<StageModel>,
    point: Entity<PointView>,
    /// The game's last picture from a check, for the time before the first start.
    preview: Option<Arc<Image>>,
    preview_revision: Option<String>,
    /// The picture of the last render. The window keeps it in the memory of the graphics card.
    drawn: Option<Arc<RenderImage>>,
    shows_touches: bool,
    drags_bar: bool,
    screen: Rc<Cell<Bounds<Pixels>>>,
    bar: Rc<Cell<Bounds<Pixels>>>,
    bar_focus: FocusHandle,
    /// The keys go to the game while its screen has the focus.
    keys: FocusHandle,
    /// The director pressed a button that starts the game, so it gets the keys.
    takes_keys: bool,
    beat: Task<()>,
}

impl StageView {
    pub fn new(
        state: Entity<AppState>,
        model: Entity<StageModel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let point = cx.new(|cx| PointView::new(state.clone(), model.clone(), window, cx));
        cx.observe_keystrokes(|view, event, window, cx| {
            let writes = event.context_stack.iter().any(|at| at.contains("Input"));
            view.on_shortcut(&event.keystroke, writes, window, cx);
        })
        .detach();
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        cx.observe(&state, |view, _, cx| view.on_state(cx)).detach();
        let keys = cx.focus_handle();
        let release = |view: &Self, cx: &mut Context<Self>| {
            view.model.update(cx, |model, _| model.release_keys());
        };
        cx.on_focus_out(&keys, window, move |view, _, _, cx| {
            release(view, cx);
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, move |view, _, cx| release(view, cx))
            .detach();
        let mut view = Self {
            state,
            model,
            point,
            preview: None,
            preview_revision: None,
            drawn: None,
            shows_touches: false,
            drags_bar: false,
            screen: Rc::default(),
            bar: Rc::default(),
            bar_focus: cx.focus_handle().tab_stop(true),
            keys,
            takes_keys: false,
            beat: Task::ready(()),
        };
        view.on_state(cx);
        view
    }

    fn on_state(&mut self, cx: &mut Context<Self>) {
        self.load_preview(cx);
        let state = self.state.read(cx);
        let lost = state.connection == Connection::Reconnecting;
        let build = play_build(state, self.model.read(cx).wanted(), cx);
        let project = state.project.as_ref();
        let wide = project.is_some_and(|project| project.read(cx).is_wide());
        self.model.update(cx, |model, cx| {
            model.set_wide(wide);
            // The build ended with its service.
            if lost && *model.status() == Status::Building {
                model.close(cx);
            }
            model.on_build(build.as_ref(), cx);
        });
        cx.notify();
    }

    /// The window keeps each picture in the memory of the graphics card until it is dropped.
    fn drop_old_picture(&mut self, window: &mut Window, cx: &App) {
        let picture = self.model.read(cx).picture().cloned();
        if self.drawn.as_ref().map(|old| old.id) != picture.as_ref().map(|new| new.id)
            && let Some(old) = std::mem::replace(&mut self.drawn, picture)
        {
            let _ = window.drop_image(old);
        }
    }

    fn load_preview(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let Some(project) = &state.project else {
            return;
        };
        let project = project.read(cx);
        let Some((path, revision)) = project.game_preview() else {
            return;
        };
        if self.preview_revision.as_ref() == Some(&revision) {
            return;
        }
        self.preview_revision = Some(revision.clone());
        let bytes = state.source.read_blob(&project.id, &path);
        cx.spawn(async move |this, cx| {
            let Ok(bytes) = bytes.await else { return };
            let _ = this.update(cx, |view, cx| {
                if view.preview_revision == Some(revision) {
                    view.preview = Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Plays a version, or the game as it is now.
    pub fn play(&mut self, version: Option<u32>, cx: &mut Context<Self>) {
        self.start(version, None, cx);
    }

    /// Plays the game as it is now, with a way of a question.
    pub fn try_way(&mut self, way: String, cx: &mut Context<Self>) {
        self.start(None, Some(way), cx);
    }

    /// With no program, the service builds it first.
    fn start(&mut self, version: Option<u32>, way: Option<String>, cx: &mut Context<Self>) {
        self.takes_keys = true;
        if version.is_none() {
            self.state.update(cx, |state, cx| state.played(cx));
        }
        let build = play_build(self.state.read(cx), version, cx);
        if self.model.update(cx, |model, cx| {
            model.begin(version, way, build.as_ref(), cx)
        }) {
            return;
        }
        let state = self.state.clone();
        let answer = state.update(cx, |state, cx| state.ask_play(version, cx));
        cx.spawn(async move |this, cx| {
            if let Err(reason) = answer.await {
                let _ = this.update(cx, |view, cx| {
                    view.model
                        .update(cx, |model, cx| model.no_build(reason, cx));
                });
            }
        })
        .detach();
    }

    /// The game takes the files of a version. The run in play goes on when it is that version.
    pub fn go_to(&mut self, version: u32, plays: bool, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let moved = state.update(cx, |state, cx| state.go_to_version(version, cx));
        cx.spawn(async move |this, cx| {
            if !moved.await {
                return;
            }
            let _ = this.update(cx, |view, cx| {
                let model = view.model.read(cx);
                let on_stage = model.program().and_then(|program| program.version);
                if on_stage == Some(version) && model.is_live() {
                    view.model.update(cx, StageModel::is_the_game);
                    state
                        .update(cx, |state, cx| state.ask_play(None, cx))
                        .detach();
                } else if plays {
                    view.play(None, cx);
                }
            });
        })
        .detach();
    }

    /// `writes` is true while the keys go into a text.
    fn on_shortcut(
        &self,
        keys: &Keystroke,
        writes: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let here = self.state.read(cx).screen == Screen::Play;
        if !here || keys.modifiers.modified() {
            return;
        }
        match keys.key.as_str() {
            "n" if !writes => self.model.update(cx, StageModel::stop_and_point),
            "escape" if self.model.read(cx).pointing().is_some() => {
                self.point.update(cx, |point, cx| point.cancel(window, cx));
            }
            _ => {}
        }
    }

    fn on_press(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let at = on_picture(
            self.screen.get(),
            event.position,
            self.model.read(cx).size(),
        );
        self.model.update(cx, |model, cx| {
            if model.pointing().is_some() {
                model.point_at(at, cx);
            } else if *model.status() == Status::Paused {
                model.play(cx);
            } else {
                model.touch(Phase::Down, Some(at));
            }
        });
    }

    fn on_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            // The button went up outside the window.
            self.on_release(cx);
            let screen = self.screen.get();
            if screen.contains(&event.position) {
                let at = on_picture(screen, event.position, self.model.read(cx).size());
                self.model.update(cx, |model, _| {
                    if model.is_wide() {
                        model.hover(at);
                    }
                });
            }
        } else if self.drags_bar {
            self.drag_bar(event.position, cx);
        } else {
            let at = on_picture(
                self.screen.get(),
                event.position,
                self.model.read(cx).size(),
            );
            self.model
                .update(cx, |model, _| model.touch(Phase::Move, Some(at)));
        }
    }

    fn on_release(&mut self, cx: &mut Context<Self>) {
        let drags_bar = std::mem::take(&mut self.drags_bar);
        self.model.update(cx, |model, cx| {
            model.touch(Phase::Up, None);
            if drags_bar {
                model.let_go(cx);
            }
        });
    }

    fn drag_bar(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let bar = self.bar.get();
        let part = ((at.x - bar.origin.x) / bar.size.width).clamp(0., 1.);
        self.model.update(cx, |model, cx| {
            let step = f64::from(part) * f64::from(model.length());
            model.hold(pixel(step, model.length()), cx);
        });
    }

    /// The arrows go one second back or on. The game goes there when the key goes up.
    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            let step = match event.keystroke.key.as_str() {
                "left" => model.step().saturating_sub(STEPS),
                "right" => model.step() + STEPS,
                _ => return,
            };
            model.hold(step, cx);
        });
    }

    /// A key for the game, while it plays.
    fn on_game_key(&self, keys: &Keystroke, down: bool, cx: &mut Context<Self>) {
        let held = keys.modifiers;
        let for_app = held.platform || held.control || held.alt;
        let taken = self.model.update(cx, |model, _| {
            !(down && for_app) && model.key(&keys.key, down)
        });
        if taken {
            cx.stop_propagation();
        }
    }

    /// `first` is the place of a game that has no version yet, so there is nothing to play.
    fn phone(
        &self,
        name: String,
        first: Option<ImageSource>,
        goblin: Option<Div>,
        cx: &mut Context<Self>,
    ) -> Div {
        let model = self.model.read(cx);
        let (width, height) = model.size();
        let wide = model.is_wide();
        let shown = f32::from(self.screen.get().size.width);
        let radius = corner(shown, wide);
        let corners = Corners::all(px(radius));
        let status = model.status();
        let live = model.is_live();
        let can_play = first.is_none();
        let preview = self.preview.clone().map(ImageSource::from).or(first);
        let screen = div()
            .id(ids::STAGE)
            .role(Role::Image)
            .test_support()
            .aria_label(name)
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
            .map(|screen| match (model.picture(), preview) {
                (Some(picture), _) => screen.child(framed(picture.clone().into(), corners)),
                (None, Some(preview)) => screen.child(framed(preview, corners)),
                (None, None) => screen,
            })
            .when(model.pointing().is_some(), |screen| {
                let veil = div().absolute().size_full().rounded(px(radius));
                screen.child(veil.bg(Rgba { a: 0.38, ..INK }))
            })
            .when(live, |screen| {
                screen
                    .cursor_pointer()
                    .track_focus(&self.keys)
                    .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| {
                        view.on_game_key(&event.keystroke, true, cx);
                    }))
                    .on_key_up(cx.listener(|view, event: &KeyUpEvent, _, cx| {
                        view.on_game_key(&event.keystroke, false, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|view, event, _, cx| view.on_press(event, cx)),
                    )
                    .when(self.shows_touches, |screen| {
                        screen.children(
                            model
                                .finger()
                                .map(|(x, y)| finger(ratio(x, width), ratio(y, height))),
                        )
                    })
            })
            .when(!live && can_play, |screen| {
                screen.child(
                    div()
                        .absolute()
                        .size_full()
                        .rounded(px(radius))
                        .bg(Rgba { a: 0.35, ..INK })
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(14.))
                        .when(*status == Status::Off, |veil| {
                            veil.child(
                                InkButton::new(ids::STAGE_START, words::PLAY)
                                    .icon(Ink::Play)
                                    .big()
                                    .jam()
                                    .on_click(cx.listener(|view, _, _, cx| view.play(None, cx))),
                            )
                            .when(wide, |veil| {
                                let hint = div().text_color(CREAM).font_weight(FontWeight::BOLD);
                                veil.child(hint.child(words::KEYS_GO_THERE))
                            })
                        }),
                )
            });
        let mark = model
            .pointing()
            .and_then(|pointing| point::mark(pointing, (width, height), shown, &Look::of(cx)));
        body(screen, radius)
            // A name can be wider than the phone.
            .child(on_top().children(goblin).children(mark))
    }

    fn side(&self, look: &Look, cx: &mut Context<Self>) -> Div {
        let model = self.model.read(cx);
        let small = model.is_small();
        let side = div().flex_1().min_w_0().flex().justify_end().items_center();
        if model.pointing().is_some() {
            let names = point::names(&self.model, look, cx);
            return side.child(enter("names", 0, names));
        }
        side.child(enter(
            "side",
            0,
            div()
                .max_w(px(SIDE))
                .flex()
                .flex_col()
                .items_start()
                .gap(px(12.))
                .child(
                    InkButton::new(ids::STAGE_AGAIN, words::FROM_THE_START)
                        .icon(Ink::Loop)
                        .disabled(model.program().is_none())
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.model.update(cx, StageModel::from_the_start);
                        })),
                )
                .child(
                    InkButton::new(
                        ids::STAGE_TOUCHES,
                        if self.shows_touches {
                            words::HIDE_TOUCHES
                        } else {
                            words::SHOW_TOUCHES
                        },
                    )
                    .icon(Ink::Eye)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.shows_touches = !view.shows_touches;
                        cx.notify();
                    })),
                )
                .child(
                    InkButton::new(
                        ids::STAGE_SMALL,
                        if small {
                            words::LARGE_PHONE
                        } else {
                            words::SMALL_PHONE
                        },
                    )
                    .icon(Ink::Full)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.model
                            .update(cx, |model, cx| model.set_small(!small, cx));
                    })),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .text_color(look.soft)
                        .child(words::MOUSE_IS_FINGER),
                ),
        ))
    }

    /// How far the run is. The director drags it to go back.
    fn track(
        &self,
        step: u32,
        length: u32,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let here = ratio(step, length.max(1));
        let focus = look.jam_text;
        div()
            .id(ids::STAGE_BAR)
            .role(Role::Slider)
            .test_support()
            .aria_label(words::THE_BAR)
            .aria_numeric_value(f64::from(step / STEPS))
            .track_focus(&self.bar_focus)
            .relative()
            .flex_1()
            .h(px(44.))
            .flex()
            .items_center()
            .rounded(px(12.))
            .border_2()
            .border_color(gpui_kit::transparent_black())
            .focus_visible(move |style| style.border_color(focus))
            .on_key_down(cx.listener(|view, event, _, cx| view.on_key(event, cx)))
            .on_key_up(cx.listener(|view, _, _, cx| view.model.update(cx, StageModel::let_go)))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(16.))
                    .child(measure(&self.bar))
                    .child(
                        div()
                            .size_full()
                            .border(px(2.5))
                            .border_color(look.line)
                            .rounded(px(10.))
                            .bg(look.panel)
                            .when(length > 0, |track| {
                                let fill = div().h_full().w(relative(here));
                                track.child(fill.rounded_l(px(7.)).bg(look.mint))
                            }),
                    )
                    // On top of the edge of the track.
                    .when(length > 0, |track| {
                        track.child(
                            div()
                                .absolute()
                                .top(px(-4.))
                                .left(relative(here))
                                .ml(px(-12.))
                                .size(px(24.))
                                .rounded_full()
                                .border(px(2.5))
                                .border_color(look.line)
                                .bg(look.panel),
                        )
                    }),
            )
            .when(length > 0, |track| {
                track.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|view, event: &MouseDownEvent, _, cx| {
                        view.drags_bar = true;
                        view.drag_bar(event.position, cx);
                    }),
                )
            })
    }

    /// What stands on top of a wide screen: the names of the things and the note, at the side where
    /// the director does not point.
    fn on_screen(&self, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let model = self.model.read(cx);
        let pointing = model.pointing()?;
        let place = div().absolute().w(px(ON_SCREEN)).occlude();
        let (width, height) = model.size();
        Some(match pointing.at {
            None => {
                let names = point::names(&self.model, look, cx).max_w_full();
                let names = card(look).p(px(16.)).child(names);
                let place = place.left(px(MARGIN)).bottom(px(MARGIN));
                place.child(enter("names", 0, names)).into_any_element()
            }
            Some((x, y)) => {
                let (left, top) = (x > width / 2, y > height / 2);
                let place = place
                    .when(left, |place| place.left(px(MARGIN)))
                    .when(!left, |place| place.right(px(MARGIN)))
                    .when(top, |place| place.top(px(MARGIN)))
                    .when(!top, |place| place.bottom(px(MARGIN)));
                let id = SharedString::from(format!("point-{left}-{top}"));
                let note = div().child(self.point.clone());
                place.child(enter(id, 0, note)).into_any_element()
            }
        })
    }

    /// A wide screen fills the stage. What stands beside a phone stands on top of it here, and only
    /// while the game stands still.
    fn wide(
        &self,
        name: String,
        goblin: Option<Div>,
        beside: Option<(String, Img)>,
        has_keys: bool,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Div {
        let model = self.model.read(cx);
        let plays = *model.status() == Status::Playing;
        let size = model.size();
        let on_screen = self.on_screen(look, cx);
        let beside = beside.filter(|_| !plays && model.pointing().is_none());
        let phone = self.phone(name, None, goblin, cx);
        let body = phone.child(
            on_top()
                .children(beside.map(|(words, goblin)| {
                    let id = SharedString::from(words.clone());
                    fade(id, 0, at_edge(words, goblin, look).left(px(8.)))
                }))
                .children(on_screen)
                .when(plays && !has_keys, |screen| {
                    let hint = tag(words::CLICK_FOR_KEYS, Voice::Before, None, look);
                    let hint = enter("click-for-keys", 0, div().child(hint));
                    let line = div().absolute().w_full().bottom(px(MARGIN));
                    screen.child(line.flex().justify_center().child(hint))
                }),
        );
        div().size_full().child(wide_body(body, size))
    }

    /// The bar under the phone.
    fn transport(&self, newer: bool, look: &Look, cx: &mut Context<Self>) -> Div {
        let model = self.model.read(cx);
        let plays = *model.status() == Status::Playing;
        let off = *model.status() == Status::Off;
        let ready = plays || off || *model.status() == Status::Paused;
        let (step, length) = (model.step(), model.length());
        let points = model.pointing().is_some();
        let old = model.wanted();
        let can_point = plays || *model.status() == Status::Paused;
        let time = |steps: u32| {
            div()
                .flex_none()
                .min_w(px(38.))
                .font_weight(FontWeight::BOLD)
                .child(time_text(steps))
        };
        div()
            .flex_none()
            .h(px(50.))
            .flex()
            .items_center()
            .gap(px(14.))
            .child(
                InkButton::new(
                    ids::STAGE_PLAY,
                    if plays { words::PAUSE } else { words::PLAY },
                )
                .round(if plays { Ink::Pause } else { Ink::Play })
                .disabled(!ready)
                .on_click(cx.listener(move |view, _, _, cx| {
                    if off {
                        view.play(None, cx);
                        return;
                    }
                    view.takes_keys = true;
                    view.model.update(cx, |model, cx| {
                        if *model.status() == Status::Playing {
                            model.pause(cx);
                        } else {
                            model.play(cx);
                        }
                    });
                })),
            )
            .when(model.is_wide() && !points, |bar| {
                bar.child(
                    InkButton::new(ids::STAGE_AGAIN, words::FROM_THE_START)
                        .round(Ink::Loop)
                        .disabled(model.program().is_none())
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.takes_keys = true;
                            view.model.update(cx, StageModel::from_the_start);
                        })),
                )
            })
            .child(time(step))
            .child(self.track(step, length, look, cx))
            .child(time(length).text_color(look.soft))
            .when(newer, |bar| {
                bar.child(
                    InkButton::new(ids::TRY_IT, words::TRY_IT)
                        .icon(Ink::Play)
                        .mint()
                        .on_click(cx.listener(|view, _, _, cx| view.play(None, cx))),
                )
            })
            .child(if let Some(version) = old.filter(|_| !points) {
                InkButton::new(ids::USE_THIS_VERSION, words::USE_THIS_VERSION)
                    .icon(Ink::Undo)
                    .disabled(!can_point)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.go_to(version, true, cx);
                    }))
            } else if points {
                InkButton::new(ids::STOP_AND_POINT, words::PLAY_ON)
                    .icon(Ink::Play)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.takes_keys = true;
                        view.model.update(cx, StageModel::play);
                    }))
            } else {
                InkButton::new(ids::STOP_AND_POINT, words::STOP_AND_POINT)
                    .key(words::POINT_KEY)
                    .jam()
                    .disabled(!can_point)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.model.update(cx, StageModel::stop_and_point);
                    }))
            })
    }

    /// The goblin beside the thing that it changes. In play the thing moves and the director needs
    /// to see it, so the goblin goes to it only while the game stands still.
    fn at_thing(&self, work: &Work, ms: Option<u64>, look: &Look, cx: &App) -> Option<Div> {
        let model = self.model.read(cx);
        if *model.status() != Status::Paused || model.pointing().is_some() {
            return None;
        }
        let name = work.thing.as_ref()?;
        let thing = model.things().into_iter().find(|t| t.name == *name)?;
        let (width, height) = model.size();
        let along = |at: i32, all: u32| {
            let at = u32::try_from(at).unwrap_or(0).min(all);
            relative(ratio(at, all))
        };
        Some(
            div()
                .absolute()
                .left(along(thing.x + thing.width, width))
                .top(along(thing.y + thing.height, height))
                .size(px(0.))
                .child(
                    div()
                        .absolute()
                        .left(px(2.))
                        .bottom(px(-6.))
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(10.))
                        .child(tag(work.line.clone(), Voice::Goblin, Some(24.), look))
                        .child(crew_at_work(work.who, SMALL_GOBLIN, true, ms)),
                ),
        )
    }

    /// What the stage says when there is no game to play.
    fn message(
        &self,
        line: Option<String>,
        ms: Option<u64>,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let card = match self.model.read(cx).status() {
            Status::Building => notice(
                crew_at_work(Department::Code, GOBLIN, false, ms),
                words::GOBLINS_BUILD,
                Some(words::GOBLINS_BUILD_TEXT.to_owned()),
                line.unwrap_or_default(),
                1,
                look,
            )
            .into_any_element(),
            Status::Stopped(problem, log) => self.stopped(*problem, log, look, cx),
            _ => return None,
        };
        let place = div().absolute().inset_0();
        let place = place.flex().items_center().justify_center();
        let id = match self.model.read(cx).status() {
            Status::Stopped(problem, _) => SharedString::from(format!("{problem:?}")),
            _ => "builds".into(),
        };
        Some(
            place
                .child(enter(id, 0, div().child(card)))
                .into_any_element(),
        )
    }

    /// Why the game stopped, and what the director can do now.
    fn stopped(&self, problem: Problem, log: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let model = self.model.read(cx);
        let project = state.project.as_ref().map(|project| project.read(cx));
        // A game that ran is good enough to run again.
        let ran = matches!(problem, Problem::Crashed | Problem::Hung);
        let before = project
            .filter(|_| !ran && model.wanted().is_none())
            .and_then(|project| project.current_version()?.before);
        let no_tools = problem == Problem::NoBuild
            && state
                .toolchain
                .status
                .as_ref()
                .is_some_and(|it| !it.ready());
        let (heading, pose) = match problem {
            Problem::NoBuild if no_tools => (words::NEEDS_TOOLS, Pose::PecAsk),
            Problem::NoBuild => (words::GAME_NOT_BUILT, Pose::PecStuck),
            Problem::NotStarted => (words::GAME_NOT_STARTED, Pose::PecPeek),
            Problem::Crashed => (words::GAME_CRASHED, Pose::PecStuck),
            Problem::Hung => (words::GAME_HUNG, Pose::PecStuck),
        };
        let can_look = !no_tools && state.can_send();
        let text = match before {
            _ if no_tools => Some(words::NEEDS_TOOLS_TEXT.to_owned()),
            _ if ran => Some(words::GAME_SAFE.to_owned()),
            Some(before) if can_look => Some(words::go_back_or_look(before)),
            _ => None,
        };
        let again = InkButton::new(ids::STAGE_START, words::TRY_AGAIN)
            .icon(Ink::Loop)
            .on_click(cx.listener(|view, _, _, cx| {
                let model = view.model.read(cx);
                let (version, way) = (model.wanted(), model.way().map(str::to_owned));
                view.start(version, way, cx);
            }));
        let said = format!("{heading}. {}\n\n```\n{log}\n```", words::LET_CODE_LOOK);
        notice(
            crew(pose, GOBLIN, false),
            heading,
            text,
            log.to_owned(),
            4,
            look,
        )
        .child(
            div()
                .mt(px(4.))
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(px(10.))
                .when(no_tools, |row| {
                    row.child(
                        InkButton::new(ids::GET_TOOLS, words::GET_TOOLS)
                            .icon(Ink::Gear)
                            .jam()
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.state
                                    .update(cx, |state, cx| state.show(Screen::Settings, cx));
                            })),
                    )
                })
                .when(can_look, |row| {
                    row.child(
                        InkButton::new(ids::LET_CODE_LOOK, words::LET_CODE_LOOK)
                            .jam()
                            .on_click(cx.listener(move |view, _, _, cx| {
                                let said = said.clone();
                                view.state.update(cx, |state, cx| state.send_chat(said, cx));
                                view.model.update(cx, StageModel::close);
                            })),
                    )
                })
                .child(if can_look || no_tools {
                    again
                } else {
                    again.jam()
                })
                .children(before.map(|before| {
                    let name = format!("{} {before}", words::VERSION);
                    InkButton::new(ids::VERSION_BEFORE, name)
                        .icon(Ink::Undo)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.go_to(before, true, cx);
                        }))
                })),
        )
        .into_any_element()
    }
}

fn play_build(state: &AppState, version: Option<u32>, cx: &App) -> Option<PlayBuild> {
    let project = state.project.as_ref()?.read(cx);
    project.build(version).cloned()
}

/// Pec or a goblin says why there is nothing to play. `detail` is what the tools said.
pub fn notice(
    goblin: Img,
    heading: &'static str,
    text: Option<String>,
    detail: String,
    lines: usize,
    look: &Look,
) -> impl gpui_kit::ParentElement + IntoElement + use<> {
    card(look)
        .id(ids::STAGE_MESSAGE)
        .role(Role::Group)
        .test_support()
        .aria_label(format!("{heading}. {detail}"))
        .w(px(400.))
        .max_w_full()
        .px(px(24.))
        .pt(px(18.))
        .pb(px(22.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.))
        .text_center()
        .child(goblin)
        .child(title(heading, 21.))
        .children(text)
        .when(!detail.is_empty(), |card| {
            card.child(
                div()
                    .w_full()
                    .text_size(px(13.))
                    .line_height(px(17.))
                    .text_color(look.soft)
                    .line_clamp(lines)
                    .child(detail),
            )
        })
}

/// The corners of a picture, for its width on the screen. That is 0 before the first layout.
pub fn corner(width: f32, wide: bool) -> f32 {
    if wide {
        WIDE_RADIUS
    } else if width > 0. {
        width * ROUND
    } else {
        RADIUS
    }
}

/// A wide `body`, as large as its place lets it be.
pub fn wide_body(body: Div, (width, height): (u32, u32)) -> Fit {
    fit(ratio(width, height), BODY + EDGE, body.size_full())
}

/// The phone around a picture. The picture has the corners of `radius`.
pub fn body(screen: impl IntoElement, radius: f32) -> Div {
    let line = |inset: f32, colour: u32, width: f32| {
        div()
            .absolute()
            .top(px(inset))
            .bottom(px(inset))
            .left(px(inset))
            .right(px(inset))
            .rounded(px(radius + BODY + EDGE - inset))
            .border(px(width))
            .border_color(rgb(colour))
    };
    div()
        .relative()
        .flex_none()
        .h_full()
        .p(px(BODY + EDGE))
        .child(screen)
        .child(line(EDGE, PHONE, BODY + 1.))
        .child(line(0., PHONE_EDGE, EDGE))
}

/// The place of the picture, on top of the phone.
pub fn on_top() -> Div {
    div().absolute().inset(px(BODY + EDGE))
}

/// The goblin that changes the game now.
struct Work {
    who: Department,
    /// Who it is and what it changes.
    line: String,
    /// The thing in the game that changes.
    thing: Option<String>,
}

fn at_work(project: &ProjectModel) -> Option<Work> {
    let run = project
        .runs
        .iter()
        .map(|run| &run.summary)
        .find(|run| run.role == RunRole::Worker && run.state == RunState::Working)?;
    let task = project.tasks().find(|task| Some(task.id) == run.task)?;
    let what = short_title(run.department, &task.title);
    let who = super::department_name(run.department);
    Some(Work {
        who: run.department,
        line: format!("{who}: {what}"),
        thing: task.thing.clone(),
    })
}

/// The goblin at the edge of the phone, with its words.
fn at_edge(words: String, goblin: Img, look: &Look) -> Div {
    div()
        .absolute()
        .bottom(px(30.))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(14.))
        .child(tag(words, Voice::Goblin, Some(40.), look).ml(px(20.)))
        .child(goblin)
}

/// What Pec says beside the game while a question has ways to try.
fn asks_to_try(project: &ProjectModel, way: Option<&str>) -> Option<String> {
    let question = project.question().filter(|question| question.is_tried())?;
    let mut options = question.options.iter();
    let plays = options.find(|option| way.is_some() && option.choice.as_deref() == way);
    Some(plays.map_or_else(|| words::TRY_EACH.to_owned(), |option| option.label.clone()))
}

/// Keeps where an element is, for the mouse.
pub fn measure(place: &Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement + use<> {
    let place = place.clone();
    canvas(move |bounds, _, _| place.set(bounds), |_, (), _, _| {})
        .absolute()
        .size_full()
}

/// The pixel of the picture under the mouse, or the nearest one.
fn on_picture(screen: Bounds<Pixels>, at: Point<Pixels>, size: (u32, u32)) -> (u32, u32) {
    let along = |at: Pixels, from: Pixels, length: Pixels, pixels: u32| {
        pixel(
            f64::from((at - from) / length) * f64::from(pixels),
            pixels - 1,
        )
    };
    (
        along(at.x, screen.origin.x, screen.size.width, size.0),
        along(at.y, screen.origin.y, screen.size.height, size.1),
    )
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "from 0 to last"
)]
fn pixel(at: f64, last: u32) -> u32 {
    at.clamp(0., f64::from(last)) as u32
}

#[expect(clippy::cast_precision_loss, reason = "a place on the screen")]
pub fn ratio(part: u32, whole: u32) -> f32 {
    part as f32 / whole as f32
}

fn finger(x: f32, y: f32) -> Div {
    div()
        .absolute()
        .left(relative(x))
        .top(relative(y))
        .ml(px(-FINGER / 2.))
        .mt(px(-FINGER / 2.))
        .size(px(FINGER))
        .rounded_full()
        .border_3()
        .border_color(CREAM)
        .bg(Rgba { a: 0.35, ..CREAM })
}

/// Draws the view again soon, for a crew that moves while the game stands still.
fn beat(moves: bool, cx: &Context<StageView>) -> Task<()> {
    if !moves {
        return Task::ready(());
    }
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(BEAT).await;
        let _ = this.update(cx, |_, cx| cx.notify());
    })
}

/// A phone in the middle of the stage, with the words of the game on its left side and who works or
/// asks on its right side.
fn upright(
    side: impl IntoElement,
    phone: impl IntoElement,
    beside: Option<(String, Img)>,
    point: Option<Entity<PointView>>,
    look: &Look,
) -> Div {
    let right = div()
        .relative()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .children(beside.map(|(words, goblin)| {
            let id = SharedString::from(words.clone());
            fade(id, 0, at_edge(words, goblin, look).left(px(-44.)))
        }))
        .children(point.map(|point| enter("point", 0, div().child(point))));
    div()
        .size_full()
        .flex()
        .gap(px(20.))
        .child(side)
        .child(phone)
        .child(right)
}

impl Render for StageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let plays = *self.model.read(cx).status() == Status::Playing;
        if plays {
            self.model.update(cx, |model, _| model.tick(Instant::now()));
            window.request_animation_frame();
        }
        self.drop_old_picture(window, cx);
        if self.model.read(cx).is_live() && std::mem::take(&mut self.takes_keys) {
            window.focus(&self.keys, cx);
        }
        let has_keys = self.keys.is_focused(window);
        let wide = self.model.read(cx).is_wide();

        let look = Look::of(cx);
        let state = self.state.read(cx);
        let Some(project) = &state.project else {
            return div();
        };
        let project = project.read(cx);
        let name = project.title().to_owned();
        let newer = self.model.read(cx).newer(project.play_build.as_ref());
        let line = match project.build(self.model.read(cx).wanted()) {
            Some(PlayBuild::Building { line }) => line.clone(),
            _ => None,
        };
        let work = at_work(project);
        let asks = asks_to_try(project, self.model.read(cx).way());
        let still = state.settings.reduce_motion || state.clock.is_pinned();
        let ms = (!still).then(|| state.clock.ms());
        let builds = *self.model.read(cx).status() == Status::Building;
        self.beat = beat(!plays && !still && (work.is_some() || builds), cx);

        if let Some(game) = project.card().filter(|_| project.is_first()) {
            let (_, place) = game_look(&game.name, &game.colours);
            let row = first_minutes::coming(project, ms, &look);
            let project = self.state.read(cx).project.clone();
            let phone = self.phone(name, Some(place), None, cx);
            let phone = if wide {
                let size = self.model.read(cx).size();
                let place = div().flex_none().w(relative(0.4)).h_full();
                place.child(wide_body(phone, size))
            } else {
                phone
            };
            let work = work.map(|work| (work.who, work.line));
            let around = project.map(|project| {
                let project = project.read(cx);
                first_minutes::stage(phone, project, &self.state, work, ms, &look, cx)
            });
            return div()
                .size_full()
                .flex()
                .flex_col()
                .gap(px(14.))
                .children(around)
                .child(row);
        }
        let message = self.message(line, ms, &look, cx);
        let shows = !self.state.read(cx).settings.hides_goblins;
        let work = work.filter(|_| shows);
        let in_game = work
            .as_ref()
            .and_then(|work| self.at_thing(work, ms, &look, cx));
        let points = self.model.read(cx).pointing().is_some();
        let beside = match asks.filter(|_| shows) {
            Some(words) => Some((words, crew(Pose::PecAsk, GOBLIN, true))),
            None => work.map(|work| (work.line, crew_at_work(work.who, GOBLIN, true, ms))),
        };
        let beside = beside.filter(|_| message.is_none() && in_game.is_none() && !points);
        let middle = div().relative().flex_1().min_h_0();
        let middle = if wide {
            middle.child(self.wide(name, in_game, beside, has_keys, &look, cx))
        } else {
            let side = if message.is_none() {
                self.side(&look, cx)
            } else {
                div().flex_1()
            };
            let phone = self.phone(name, None, in_game, cx);
            let point = points.then(|| self.point.clone());
            middle.child(upright(side, phone, beside, point, &look))
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .on_mouse_move(cx.listener(|view, event, _, cx| view.on_move(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| view.on_release(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| view.on_release(cx)),
            )
            .child(middle.children(message))
            .child(self.transport(newer, &look, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, size};

    #[test]
    fn the_mouse_finds_the_pixel_of_the_picture() {
        let screen = Bounds {
            origin: point(px(100.), px(50.)),
            size: size(px(195.), px(422.)),
        };
        let at = |x, y| on_picture(screen, point(px(x), px(y)), (780, 1688));
        assert_eq!(at(100., 50.), (0, 0));
        assert_eq!(at(197.5, 261.), (390, 844));
        assert_eq!(at(0., 9999.), (0, 1687), "the nearest pixel");
    }
}
