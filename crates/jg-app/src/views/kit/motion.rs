//! How things come, go and move: the same on each screen. With less movement, everything is at its
//! place at once.

use std::time::Duration;

use gpui_kit::base::{Presence, Transition};
use gpui_kit::{
    AnimationElement, AnimationExt as _, AnyElement, App, AvailableSpace, Bounds, Div, Element,
    ElementId, Global, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    ParentElement as _, Pixels, Point, Position, RenderOnce, Rgba, SharedString, Size, Style,
    Styled, Window, div, point, px, relative, size,
};

use super::TOP_BAR;
use crate::theme::Look;

/// The clock of the window.
pub type Instant = std::time::Instant;

const COMES: Duration = Duration::from_millis(320);
const GOES: Duration = Duration::from_millis(130);
/// Things that come together start this long after each other.
const STEP: Duration = Duration::from_millis(55);
/// How far a thing comes up.
const RISE: f32 = 14.;
/// A smaller move than this is not worth a glide.
const NEAR: f32 = 0.5;

/// Fast at first, then slow.
fn slows(part: f32) -> f32 {
    1. - (1. - part.clamp(0., 1.)).powi(4)
}

fn part_of(since: Instant, wait: Duration, all: Duration, cx: &App) -> f32 {
    let now = cx.background_executor().now();
    let elapsed = now.saturating_duration_since(since).saturating_sub(wait);
    (elapsed.as_secs_f32() / all.as_secs_f32()).min(1.)
}

/// The change from one screen to the next one. The root sets it, and each screen reads it.
#[derive(Clone, Copy)]
pub struct Scene {
    since: Instant,
    leaves: bool,
    /// Both screens have the bar of the game, so it stands still.
    keeps_bar: bool,
}

impl Global for Scene {}

impl Scene {
    pub fn come(keeps_bar: bool, cx: &mut App) {
        Self::set(false, keeps_bar, cx);
    }

    pub fn leave(keeps_bar: bool, cx: &mut App) {
        Self::set(true, keeps_bar, cx);
    }

    fn set(leaves: bool, keeps_bar: bool, cx: &mut App) {
        let since = cx.background_executor().now();
        cx.set_global(Self {
            since,
            leaves,
            keeps_bar,
        });
    }

    pub fn is_leaving(&self) -> bool {
        self.leaves
    }

    pub fn is_over(&self, cx: &App) -> bool {
        let all = if self.leaves { GOES } else { COMES + STEP * 3 };
        cx.reduce_motion() || part_of(self.since, Duration::ZERO, all, cx) >= 1.
    }

    /// The wall colour in front of a screen that goes or comes: a card that is only half there would
    /// show its shadow through its paper.
    pub fn veil(look: &Look, cx: &App) -> Option<Div> {
        let scene = cx.try_global::<Self>().filter(|scene| !scene.is_over(cx))?;
        let thick = if scene.leaves {
            part_of(scene.since, Duration::ZERO, GOES, cx)
        } else {
            1. - slows(part_of(scene.since, Duration::ZERO, COMES, cx))
        };
        let ground = Rgba {
            a: thick,
            ..look.wall
        };
        let veil = div().absolute().left_0().right_0().bottom_0().bg(ground);
        Some(veil.top(px(if scene.keeps_bar { TOP_BAR } else { 0. })))
    }

    /// How far below its place a part is.
    fn below(order: u8, cx: &App) -> f32 {
        let scene = cx.try_global::<Self>();
        let Some(scene) = scene.filter(|scene| !scene.leaves && !cx.reduce_motion()) else {
            return 0.;
        };
        RISE * (1. - slows(part_of(scene.since, STEP * u32::from(order), COMES, cx)))
    }
}

/// A part of a screen, which comes up with it. It is not an `absolute` element.
pub fn part<E: Styled>(order: u8, element: E, cx: &App) -> E {
    element.relative().top(px(Scene::below(order, cx)))
}

fn once(order: u8) -> (gpui_kit::Animation, impl Fn(f32) -> f32 + 'static) {
    let wait = STEP * u32::from(order);
    let all = wait + COMES;
    let wait = wait.as_secs_f32() / all.as_secs_f32();
    (gpui_kit::Animation::new(all), move |at| {
        slows((at - wait) / (1. - wait))
    })
}

/// A thing that comes up to its place when its id is new. It is not an `absolute` element.
pub fn enter<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    order: u8,
    element: E,
) -> AnimationElement<E> {
    let (animation, here) = once(order);
    element.with_animation(id, animation, move |element, at| {
        let here = here(at);
        let below = RISE * (1. - here);
        element.opacity(here).relative().top(px(below))
    })
}

/// A thing that comes at its place when its id is new.
pub fn fade<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    order: u8,
    element: E,
) -> AnimationElement<E> {
    let (animation, here) = once(order);
    element.with_animation(id, animation, move |element, at| element.opacity(here(at)))
}

/// How much there is of a thing that comes and goes. `None` when it is gone.
pub fn presence(
    id: impl Into<SharedString>,
    here: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<f32> {
    let sample = Presence::new(id.into(), here)
        .transition(Transition::new(COMES))
        .sample(window, cx);
    sample.should_render().then(|| slows(sample.progress))
}

/// 0, then 1, then 0 again.
fn wave(at: f32) -> f32 {
    (1. - (at * std::f32::consts::TAU).cos()) / 2.
}

/// A goblin that waits breathes, so the director sees that the app is alive.
pub fn breathe<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    element: E,
) -> AnimationElement<E> {
    let slow = gpui_kit::Animation::new(Duration::from_millis(2200)).repeat();
    element.with_animation(id, slow.with_max_fps(30.), |element, at| {
        element.relative().top(px(-6. * wave(at)))
    })
}

/// A sign that something works now. `order` starts it later than the one before it.
pub fn pulse<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    order: u8,
    element: E,
) -> AnimationElement<E> {
    let slow = gpui_kit::Animation::new(Duration::from_millis(1600)).repeat();
    let later = f32::from(order) * 0.12;
    element.with_animation(id, slow.with_max_fps(12.), move |element, at| {
        element.opacity(1. - 0.6 * wave((at - later).rem_euclid(1.)))
    })
}

/// Words at a fixed place that change: the old ones go while the new ones come.
#[derive(IntoElement)]
pub struct Turns {
    id: ElementId,
    text: SharedString,
    draw: Box<dyn Fn(SharedString) -> Div>,
}

impl Turns {
    pub fn new(
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        draw: impl Fn(SharedString) -> Div + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            draw: Box::new(draw),
        }
    }
}

struct Turn {
    text: SharedString,
    old: Option<SharedString>,
    since: Instant,
}

impl RenderOnce for Turns {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let now = cx.background_executor().now();
        let state = window.use_keyed_state(self.id, cx, |_, _| Turn {
            text: self.text.clone(),
            old: None,
            since: now,
        });
        if state.read(cx).text != self.text {
            state.update(cx, |turn, _| {
                turn.old = Some(std::mem::replace(&mut turn.text, self.text.clone()));
                turn.since = now;
            });
        }
        let turn = state.read(cx);
        let new = (self.draw)(self.text);
        let Some(old) = turn.old.clone().filter(|_| !cx.reduce_motion()) else {
            return div().relative().child(new);
        };
        let gone = part_of(turn.since, Duration::ZERO, GOES, cx);
        let here = slows(part_of(turn.since, GOES / 2, COMES, cx));
        if here < 1. {
            window.request_animation_frame();
        }
        let turns = div().relative().child(new.opacity(here));
        if gone >= 1. {
            return turns;
        }
        let before = div().absolute().top_0().left_0().w_full();
        turns.child(before.child((self.draw)(old).opacity(1. - gone)))
    }
}

/// Where a thing was, for one that glides.
#[derive(Clone, Copy)]
struct Place {
    at: Point<Pixels>,
    scrolled: Point<Pixels>,
    view: Size<Pixels>,
    /// How far it was from its place when the glide started.
    from: Point<Pixels>,
    since: Instant,
}

/// A thing that glides when the things around it push it to another place.
pub struct Glide {
    id: ElementId,
    /// The list scrolls by itself, so a scroll is a move too.
    follows: bool,
    child: AnyElement,
}

impl Glide {
    pub fn new(id: impl Into<ElementId>, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            follows: false,
            child: child.into_any_element(),
        }
    }

    #[must_use]
    pub fn follows(mut self, follows: bool) -> Self {
        self.follows = follows;
        self
    }
}

impl Element for Glide {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let now = cx.background_executor().now();
        let at = bounds.origin;
        let (scrolled, view) = (window.element_offset(), window.viewport_size());
        let new = Place {
            at,
            scrolled,
            view,
            from: Point::default(),
            since: now,
        };
        let scene = cx.try_global::<Scene>();
        let snaps = cx.reduce_motion() || scene.is_some_and(|scene| !scene.is_over(cx));
        let follows = self.follows;
        let away = window.with_optional_element_state(id, |old: Option<Option<Place>>, _| {
            let old = old.flatten().filter(|old| !snaps && old.view == view);
            let Some(old) = old else {
                return (Point::default(), Some(new));
            };
            let left = 1. - slows(part_of(old.since, Duration::ZERO, COMES, cx));
            let left = point(old.from.x * left, old.from.y * left);
            let mut moved = at - old.at;
            if !follows {
                moved -= scrolled - old.scrolled;
            }
            if moved.x.abs() < px(NEAR) && moved.y.abs() < px(NEAR) {
                let place = Place {
                    from: old.from,
                    since: old.since,
                    ..new
                };
                return (left, Some(place));
            }
            let from = left - moved;
            (from, Some(Place { from, ..new }))
        });
        if away != Point::default() {
            window.request_animation_frame();
        }
        window.with_element_offset(away, |window| self.child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// The paper behind the words of a card. When the words need more room, the paper grows to it.
pub struct Paper {
    id: ElementId,
    /// Its size comes later.
    blank: Option<Div>,
    drawn: Option<AnyElement>,
}

#[derive(Clone, Copy)]
struct Height {
    from: Pixels,
    to: Pixels,
    since: Instant,
}

/// `words` stand on `paper`, which has no words of its own.
pub fn on_paper(id: impl Into<ElementId>, paper: Div, words: Div) -> Div {
    let paper = Paper {
        id: id.into(),
        blank: Some(paper),
        drawn: None,
    };
    div().relative().flex().flex_col().child(paper).child(words)
}

impl Element for Paper {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        style.inset.top = px(0.).into();
        style.inset.left = px(0.).into();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let to = bounds.size.height;
        let still = Height {
            from: to,
            to,
            since: cx.background_executor().now(),
        };
        let height = window.with_optional_element_state(id, |old: Option<Option<Height>>, _| {
            let Some(old) = old.flatten().filter(|_| !cx.reduce_motion()) else {
                return (to, Some(still));
            };
            let here = slows(part_of(old.since, Duration::ZERO, COMES, cx));
            let height = old.from + (old.to - old.from) * here;
            if (old.to - to).abs() < px(NEAR) {
                return (height, Some(old));
            }
            let from = height;
            (height, Some(Height { from, ..still }))
        });
        if (height - to).abs() >= px(NEAR) {
            window.request_animation_frame();
        }
        let paper = self.blank.take().map(|paper| {
            let mut paper = paper.w(bounds.size.width).h(height).into_any_element();
            let room = size(
                AvailableSpace::Definite(bounds.size.width),
                AvailableSpace::Definite(height),
            );
            paper.layout_as_root(room, window, cx);
            paper.prepaint_at(bounds.origin, window, cx);
            paper
        });
        self.drawn = paper;
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(paper) = &mut self.drawn {
            paper.paint(window, cx);
        }
    }
}
