//! The studio: the room, and one character with a status line per department.
//! Clicking a character opens its department.

pub mod character;
pub mod sprites;

use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, Pixels, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Task, TestSupportExt as _, TextAlign, Window, div, img, px,
};

use crate::clock::AnimationClock;
use crate::ids;
use crate::models::AppState;
use crate::models::project::{CharacterState, DEPARTMENTS};
use crate::studio::character::Character;
use crate::studio::sprites::{Manifest, SpriteStore};
use crate::views::Screen;
use jg_protocol::jg_domain::task::Department;

const STATUS_WIDTH: f32 = 300.;

pub struct StudioView {
    state: Entity<AppState>,
    store: SpriteStore,
    characters: Vec<Character>,
    clock: AnimationClock,
    reduce_motion: bool,
    _ticker: Option<Task<()>>,
}

impl StudioView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let store = SpriteStore::new(Manifest::load());
        let clock = state.read(cx).clock;
        // A repaint at the fastest loop's fps, only while the studio is shown and the clock runs.
        let ticker = (!clock.is_pinned()).then(|| {
            let fps = store
                .manifest
                .character
                .iter()
                .flat_map(|spec| &spec.loops)
                .map(|spec| spec.fps)
                .max()
                .unwrap_or(1)
                .max(1);
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(1000 / u64::from(fps)))
                        .await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            })
        });
        Self {
            state,
            store,
            characters: DEPARTMENTS
                .iter()
                .map(|_| Character::new(CharacterState::Idle))
                .collect(),
            clock,
            reduce_motion: false,
            _ticker: ticker,
        }
    }
}

impl StudioView {
    /// One character, clickable, and the point under its feet (window points, in the room).
    fn spot(
        &mut self,
        slot: usize,
        department: Department,
        desired: CharacterState,
        scale: f32,
        window: &mut Window,
    ) -> Option<(AnyElement, [f32; 2])> {
        let spec = self.store.manifest.character(department.as_str())?.clone();
        let (clock, still) = (self.clock, self.reduce_motion);
        let previous = self.characters[slot].shown;
        let shown = self.characters[slot].step(
            desired,
            clock.ms(),
            |state| {
                spec.loop_spec(state)
                    .map_or((1, 1), |spec| (spec.frames, spec.fps))
            },
            clock.is_pinned(),
            still,
        );
        if shown.state != previous {
            self.store.release(&spec.id, previous, window);
        }
        let size = spec.display_size * scale;
        let [x, y] = spec.anchor.map(|value| value * scale);
        let frames = self.store.frames(&spec.id, shown.state);
        let frame = frames
            .get(shown.frame as usize)
            .or_else(|| frames.first())
            .cloned();
        let state = self.state.clone();
        let mut element = div()
            .id(SharedString::from(ids::spot(department)))
            .role(Role::Button)
            .test_support()
            .aria_label(crate::views::department_name(department))
            .absolute()
            .left(px(x - size / 2.))
            .top(px(y - size))
            .size(px(size))
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                state.update(cx, |state, cx| {
                    state.show(Screen::Department(department), cx);
                });
            });
        if let Some(frame) = frame {
            element = element.child(img(frame).size_full());
        }
        Some((element.into_any_element(), [x, y]))
    }
}

impl Render for StudioView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let clock = state.clock;
        self.clock = clock;
        self.reduce_motion = state.settings.reduce_motion;
        let statuses: Vec<_> = match &state.project {
            Some(project) => {
                let project = project.read(cx);
                DEPARTMENTS
                    .iter()
                    .map(|&department| project.department_status(department, clock.offset()))
                    .collect()
            }
            None => Vec::new(),
        };
        let Some(room_layer) = self.store.manifest.room.layers.first().cloned() else {
            return div();
        };

        // The room fills the space next to the sidebar, keeping its shape.
        let viewport = window.viewport_size();
        let room_w = f32::from(room_layer.width);
        let room_h = f32::from(room_layer.height);
        let free_w = f32::from(viewport.width) - crate::views::nav::WIDTH - 48.;
        let free_h = f32::from(viewport.height) - 48.;
        let scale = (free_w / room_w).min(free_h / room_h).max(0.1);
        let at = |value: f32| -> Pixels { px(value * scale) };

        let mut room = div().relative().w(at(room_w)).h(at(room_h)).flex_none();
        for image in self.store.room() {
            room = room.child(
                img(image.clone())
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            );
        }

        let background = cx.theme().background.opacity(0.85);
        let foreground = cx.theme().foreground;
        for (slot, (&department, status)) in DEPARTMENTS.iter().zip(&statuses).enumerate() {
            let Some((character, [x, y])) =
                self.spot(slot, department, status.character, scale, window)
            else {
                continue;
            };
            room = room.child(character).child(
                div()
                    .id(SharedString::from(ids::status(department)))
                    .role(Role::Status)
                    .test_support()
                    .aria_label(status.line.clone())
                    .absolute()
                    .left(px(x - STATUS_WIDTH / 2.))
                    .top(px(y + 2.))
                    .w(px(STATUS_WIDTH))
                    .text_align(TextAlign::Center)
                    .text_sm()
                    .child(
                        div()
                            .px_2()
                            .rounded_md()
                            .bg(background)
                            .text_color(foreground)
                            .child(status.line.clone()),
                    ),
            );
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(room)
    }
}
