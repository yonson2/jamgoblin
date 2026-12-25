//! The window root: the current screen, the notice and the error screens.

use std::time::Duration;

use gpui_kit::base::{ReduceMotionPreference, set_reduce_motion_preference};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};

use crate::audio::{Audio, AudioStatus};
use crate::models::project::ProjectModel;
use crate::models::{AppState, Connection, ErrorScreen};
use crate::theme::{FONT, Look};
use crate::views::Screen;
use crate::views::director::{Bindings, Controls};
use crate::views::game_parts::PartsView;
use crate::views::goblins::GoblinsView;
use crate::views::kit::motion::{self, Instant, Scene};
use crate::views::kit::{Ink, InkButton, Pose, TOP_BAR, card, crew, face, room};
use crate::views::new_game::NewGameView;
use crate::views::play::PlayView;
use crate::views::settings::SettingsView;
use crate::views::shelf::ShelfView;
use crate::{ids, words};

/// The old screen stays this long while the next game opens.
const HOLD: Duration = Duration::from_millis(700);

/// What the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// Pec, until the game opens.
    Waits,
    At(Screen),
}

impl Place {
    fn has_bar(self) -> bool {
        matches!(self, Self::At(screen) if screen.is_of_game())
    }
}

pub struct RootView {
    pub state: Entity<AppState>,
    pub audio: Audio,
    pub bindings: Bindings,
    shelf: Option<Entity<ShelfView>>,
    new_game: Option<Entity<NewGameView>>,
    /// It stays while its project is open, so the game waits for the director.
    play: Option<Entity<PlayView>>,
    parts: Option<Entity<PartsView>>,
    goblins: Option<Entity<GoblinsView>>,
    settings: Option<Entity<SettingsView>>,
    /// It is the screen from before until that screen is gone.
    place: Option<Place>,
    waits: Option<Instant>,
    /// The last notice. It stays until the paper is gone.
    said: Option<(String, bool)>,
    /// Less movement, as the settings said at the last render.
    still: Option<bool>,
    /// The director took the window by its bar.
    drags: bool,
}

impl RootView {
    pub fn new(state: Entity<AppState>, audio: Audio, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            audio,
            bindings: std::rc::Rc::new(|_, _| Controls::default()),
            shelf: None,
            new_game: None,
            play: None,
            parts: None,
            goblins: None,
            settings: None,
            place: None,
            waits: None,
            said: None,
            still: None,
            drags: false,
        }
    }

    /// Everything moves as the settings and the computer say. With a pinned clock nothing moves.
    fn set_movement(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let still = state.settings.reduce_motion || state.clock.is_pinned();
        if self.still.replace(still) != Some(still) {
            let preference = if still {
                ReduceMotionPreference::Reduce
            } else {
                ReduceMotionPreference::System
            };
            set_reduce_motion_preference(preference, cx);
        }
    }

    /// Goes to `to`: first the old screen goes, then the new one comes.
    fn turn(&mut self, to: Place, window: &Window, cx: &mut Context<Self>) -> Place {
        let still = cx.reduce_motion();
        let Some(here) = self.place.filter(|_| !still) else {
            if self.place != Some(to) {
                self.place = Some(to);
                Scene::come(false, cx);
            }
            return to;
        };
        if to != Place::Waits || here == Place::Waits {
            self.waits = None;
        } else {
            let now = cx.background_executor().now();
            let waits = *self.waits.get_or_insert(now);
            if now.saturating_duration_since(waits) < HOLD {
                window.request_animation_frame();
                return here;
            }
        }
        let keeps_bar = here.has_bar() && to.has_bar();
        let scene = *cx.global::<Scene>();
        if here == to {
            if scene.is_leaving() {
                Scene::come(keeps_bar, cx);
            }
        } else if !scene.is_leaving() {
            Scene::leave(keeps_bar, cx);
        } else if scene.is_over(cx) {
            self.place = Some(to);
            Scene::come(keeps_bar, cx);
        }
        if !cx.global::<Scene>().is_over(cx) {
            window.request_animation_frame();
        }
        self.place.unwrap_or(to)
    }

    /// On macOS the bar of a screen is the title bar.
    fn title_bar(cx: &Context<Self>) -> Div {
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(TOP_BAR))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event: &MouseDownEvent, window, _| {
                    // A button took the click.
                    if window.default_prevented() {
                        return;
                    }
                    if event.click_count == 2 {
                        window.titlebar_double_click();
                    } else {
                        view.drags = true;
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, _| view.drags = false),
            )
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, window, _| {
                let held = event.pressed_button == Some(MouseButton::Left);
                if std::mem::take(&mut view.drags) && held {
                    window.start_window_move();
                }
            }))
    }

    /// Lets go of what `screen` does not show.
    fn leave(
        &mut self,
        screen: Screen,
        project: &Entity<ProjectModel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .play
            .as_ref()
            .is_some_and(|play| play.read(cx).project != project.read(cx).id)
        {
            self.play = None;
        }
        if screen != Screen::Play
            && let Some(play) = &self.play
        {
            play.clone().update(cx, |play, cx| play.pause(cx));
        }
        self.leave_parts(screen, window, cx);
    }

    fn leave_parts(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        if screen != Screen::Goblins {
            self.goblins = None;
        }
        if screen != Screen::Parts
            && let Some(parts) = self.parts.take()
        {
            parts.update(cx, |parts, _| parts.release(window));
        }
    }

    fn screen(
        &mut self,
        screen: Screen,
        project: &Entity<ProjectModel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.leave(screen, project, window, cx);
        match screen {
            Screen::Shelf | Screen::NewGame | Screen::Settings => {
                unreachable!("they need no game")
            }
            Screen::Parts => {
                let (state, audio) = (self.state.clone(), self.audio.clone());
                let bindings = self.bindings.clone();
                self.parts
                    .get_or_insert_with(|| cx.new(|cx| PartsView::new(state, audio, bindings, cx)))
                    .clone()
                    .into_any_element()
            }
            Screen::Goblins => {
                let (state, bindings) = (self.state.clone(), self.bindings.clone());
                self.goblins
                    .get_or_insert_with(|| cx.new(|cx| GoblinsView::new(state, bindings, cx)))
                    .clone()
                    .into_any_element()
            }
            Screen::Play => {
                let state = self.state.clone();
                self.play
                    .get_or_insert_with(|| {
                        cx.new(|cx| {
                            PlayView::new(
                                state,
                                project.read(cx).id.clone(),
                                self.bindings.clone(),
                                self.audio.status() == AudioStatus::Ready,
                                window,
                                cx,
                            )
                        })
                    })
                    .clone()
                    .into_any_element()
            }
        }
    }
}

impl RootView {
    /// The screens that need no open game.
    fn home(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if screen != Screen::Shelf {
            self.shelf = None;
        }
        if screen != Screen::NewGame {
            self.new_game = None;
        }
        if screen != Screen::Settings {
            self.settings = None;
        }
        let state = self.state.clone();
        match screen {
            Screen::Shelf => {
                let view = &mut self.shelf;
                let view = view.get_or_insert_with(|| cx.new(|cx| ShelfView::new(state, cx)));
                view.clone().into_any_element()
            }
            Screen::NewGame => {
                let view = &mut self.new_game;
                let view =
                    view.get_or_insert_with(|| cx.new(|cx| NewGameView::new(state, window, cx)));
                view.clone().into_any_element()
            }
            Screen::Settings => {
                let view = &mut self.settings;
                let view = view.get_or_insert_with(|| cx.new(|cx| SettingsView::new(state, cx)));
                view.clone().into_any_element()
            }
            Screen::Play | Screen::Parts | Screen::Goblins => unreachable!("they need a game"),
        }
    }
}

impl RootView {
    /// What the app says over any screen, on a card that hides nothing important.
    fn notice(&mut self, look: &Look, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let state = self.state.read(cx);
        let says = if state.connection == Connection::Reconnecting {
            Some((words::RECONNECTING.to_owned(), true))
        } else {
            state.notice.clone().map(|notice| (notice, false))
        };
        let here = motion::presence("notice", says.is_some(), window, cx)?;
        if says.is_some() {
            self.said = says;
        }
        let (text, lost) = self.said.clone()?;
        let close = InkButton::new(ids::NOTICE_CLOSE, words::CLOSE)
            .icon_only(Ink::Close)
            .quiet()
            .on_click(cx.listener(|view, _, _, cx| {
                view.state.update(cx, |state, cx| {
                    state.notice = None;
                    cx.notify();
                });
            }));
        let words = div()
            .id(ids::NOTICE)
            .role(Role::Alert)
            .test_support()
            .aria_label(text.clone())
            .flex_1()
            .min_w_0()
            .line_clamp(4)
            .child(text);
        let paper = card(look)
            .occlude()
            .max_w(px(560.))
            .min_h(px(62.))
            .pl(px(10.))
            .pr(px(if lost { 20. } else { 8. }))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(12.))
            .font_family(FONT)
            .text_size(px(15.))
            .line_height(px(21.))
            .font_weight(FontWeight::BOLD)
            .child(face(look))
            .child(words)
            .when(!lost, |paper| paper.child(close));
        // Under the buttons of the top bar.
        let place = div()
            .absolute()
            .top(px(TOP_BAR - 24. * (1. - here)))
            .left_0()
            .right_0()
            .opacity(here);
        Some(place.flex().justify_center().px(px(24.)).child(paper))
    }
}

/// Pec waits with the director for the service, or says why the app cannot start.
fn alone(text: &'static str, pose: Pose, look: &Look) -> Div {
    room(look)
        .items_center()
        .justify_center()
        .gap(px(14.))
        .child(crew(pose, 190., false))
        .child(
            div()
                .max_w(px(460.))
                .text_center()
                .text_size(px(18.))
                .line_height(px(25.))
                .child(text),
        )
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.set_movement(cx);
        let theme = cx.theme().clone();
        let look = Look::of(cx);
        let root = div()
            .relative()
            .size_full()
            .flex()
            .text_sm()
            .bg(look.wall)
            .text_color(theme.foreground)
            .when(cfg!(target_os = "macos"), |root| {
                root.child(Self::title_bar(cx))
            });
        let state = self.state.read(cx);
        if let Some(error) = state.error {
            return root.child(match error {
                ErrorScreen::DamagedInstall => alone(words::DAMAGED_INSTALL, Pose::PecStuck, &look),
                ErrorScreen::NewerFormat => alone(words::NEWER_FORMAT, Pose::PecStuck, &look),
            });
        }
        let project = state.game().cloned();
        let to = match state.screen {
            screen if screen.is_of_game() && project.is_none() => Place::Waits,
            screen => Place::At(screen),
        };
        let place = self.turn(to, window, cx);
        let content = match (place, project) {
            (Place::At(screen), Some(project)) if screen.is_of_game() => {
                self.screen(screen, &project, window, cx)
            }
            (Place::At(screen), _) if !screen.is_of_game() => {
                let home = self.home(screen, window, cx);
                if let Some(play) = &self.play {
                    play.clone().update(cx, |play, cx| play.pause(cx));
                }
                self.leave_parts(screen, window, cx);
                home
            }
            _ => {
                let waits = alone(words::CONNECTING, Pose::PecSit, &look);
                motion::part(0, waits, cx).into_any_element()
            }
        };
        let notice = self.notice(&look, window, cx);
        root.child(div().relative().size_full().child(content))
            .children(Scene::veil(&look, cx))
            // Nobody clicks on a screen that goes.
            .when(place != to, |root| {
                root.child(div().absolute().size_full().occlude())
            })
            .children(notice)
    }
}
