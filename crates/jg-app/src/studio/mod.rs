//! The studio: the room, and one character with a status line per department.
//! Clicking a character opens its department.

pub mod character;
pub mod sprites;

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, Pixels, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Task, TestSupportExt as _, Window, div, img, px,
};

use crate::clock::AnimationClock;
use crate::ids;
use crate::models::AppState;
use crate::models::project::{CharacterState, DEPARTMENTS};
use crate::studio::character::Character;
use crate::studio::sprites::{Manifest, SpriteStore};
use crate::views::parts::{Tone, chip, count_pill, notice, open_button, run_tone};
use crate::views::{Screen, department_name};
use crate::words;
use jg_protocol::jg_domain::task::Department;

const LABEL_WIDTH: f32 = 240.;
/// A label with a one-line status.
const LABEL_HEIGHT: f32 = 50.;
/// The least space between a label and the room's edge.
const EDGE: f32 = 12.;
const PAD: f32 = 24.;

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
            .rounded_xl()
            .cursor_pointer()
            .hover(|style| style.bg(gpui_kit::white().opacity(0.25)))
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

impl StudioView {
    /// The line above the room: how many work, and what needs the director.
    fn summary(&self, counts: [usize; 4], cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let state = self.state.read(cx);
        let (needs_you, paused) = state.project.as_ref().map_or((0, None), |project| {
            let project = project.read(cx);
            (
                project.needs_you().len(),
                project.paused_summary(state.clock.offset()),
            )
        });
        let [working, paused_count, idle, done] = counts;
        let mut counts_row = div().flex().items_center().gap_4();
        for (word, count, tone) in [
            (words::WORKING, working, Tone::Good),
            (words::PAUSED, paused_count, Tone::Warning),
            (words::IDLE, idle, Tone::Neutral),
            (words::DONE, done, Tone::Good),
        ] {
            if count > 0 {
                counts_row =
                    counts_row.child(chip(word, tone, theme).child(count_pill(count, theme)));
            }
        }
        let alert = if needs_you > 0 {
            let text = if needs_you == 1 {
                format!("1 {}", words::THING_NEEDS_YOU)
            } else {
                format!("{needs_you} {}", words::THINGS_NEED_YOU)
            };
            Some(
                notice(Tone::Danger, theme)
                    .id(ids::STUDIO_ALERT)
                    .role(Role::Alert)
                    .test_support()
                    .aria_label(text.clone())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text),
                    )
                    .child(open_button(
                        "studio-open-needs-you",
                        words::OPEN_NEEDS_YOU,
                        Screen::NeedsYou,
                        &self.state,
                    )),
            )
        } else {
            paused.map(|text| {
                notice(Tone::Warning, theme)
                    .id(ids::STUDIO_ALERT)
                    .role(Role::Alert)
                    .test_support()
                    .aria_label(text.clone())
                    .child(Icon::new(IconName::Clock).size(px(16.)))
                    .child(div().flex_1().min_w_0().child(text))
            })
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(counts_row)
            .children(alert)
            .into_any_element()
    }
}

impl Render for StudioView {
    #[allow(clippy::too_many_lines, reason = "one element tree")]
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
                    .map(|&department| {
                        let status = project.department_status(department, clock.offset());
                        let tone = if status.line == words::IDLE {
                            Tone::Neutral
                        } else {
                            run_tone(project.department_state(department))
                        };
                        (status, tone)
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        let Some(room_layer) = self.store.manifest.room.layers.first().cloned() else {
            return div();
        };
        let mut counts = [0; 4];
        for (status, _) in &statuses {
            match status.character {
                CharacterState::Working => counts[0] += 1,
                CharacterState::Done => counts[3] += 1,
                _ if status.line.starts_with(words::PAUSED) => counts[1] += 1,
                _ if status.line == words::IDLE => counts[2] += 1,
                _ => {}
            }
        }
        let summary = self.summary(counts, cx);
        let has_alert = statuses.is_empty()
            || self.state.read(cx).project.as_ref().is_some_and(|project| {
                let project = project.read(cx);
                !project.needs_you().is_empty() || project.paused_summary(clock.offset()).is_some()
            });

        // The room fills the space under the summary, keeping its shape.
        let viewport = window.viewport_size();
        let room_w = f32::from(room_layer.width);
        let room_h = f32::from(room_layer.height);
        let summary_h = if has_alert { 132. } else { 36. };
        let free_w = f32::from(viewport.width) - crate::views::nav::WIDTH - 2. * PAD;
        let free_h = f32::from(viewport.height) - 2. * PAD - summary_h;
        let scale = (free_w / room_w).min(free_h / room_h).max(0.1);
        let at = |value: f32| -> Pixels { px(value * scale) };

        let theme = cx.theme().clone();
        let mut room = div()
            .relative()
            .w(at(room_w))
            .h(at(room_h))
            .flex_none()
            .rounded_xl()
            .overflow_hidden()
            .border_1()
            .border_color(theme.border);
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
        if theme.mode.is_dark() {
            // The cream room would glare in a dark window.
            room = room.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(theme.background.opacity(0.45)),
            );
        }

        let (room_width, room_height) = (room_w * scale, room_h * scale);
        for (slot, (&department, (status, tone))) in DEPARTMENTS.iter().zip(&statuses).enumerate() {
            let Some((character, [x, y])) =
                self.spot(slot, department, status.character, scale, window)
            else {
                continue;
            };
            let left =
                (x - LABEL_WIDTH / 2.).clamp(EDGE, (room_width - LABEL_WIDTH - EDGE).max(EDGE));
            room = room.child(character).child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px((y + 2.).min(room_height - LABEL_HEIGHT - EDGE)))
                    .w(px(LABEL_WIDTH))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id(SharedString::from(ids::status(department)))
                            .role(Role::Status)
                            .test_support()
                            .aria_label(status.line.clone())
                            .max_w(px(LABEL_WIDTH))
                            .px_2p5()
                            .py_1()
                            .rounded_md()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.popover)
                            .text_color(theme.foreground)
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(department_name(department)),
                            )
                            .child(
                                chip(status.line.clone(), *tone, &theme)
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .text_center(),
                            ),
                    ),
            );
        }
        div()
            .size_full()
            .p(px(PAD))
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .child(div().w(at(room_w)).child(summary))
            .child(room)
    }
}
