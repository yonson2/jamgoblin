//! The studio: the room, and one character with a status line per department.
//! Clicking a character opens its department.

pub mod character;
pub mod sprites;

use std::fmt::Write as _;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Task, TestSupportExt as _, Window, div, img, px,
};

use crate::clock::AnimationClock;
use crate::ids;
use crate::models::AppState;
use crate::models::project::{CharacterState, DEPARTMENTS};
use crate::studio::character::Character;
use crate::studio::sprites::{Manifest, SpriteStore};
use crate::views::parts::{Tone, chip, count_pill, dot, notice, open_button, page_title, run_tone};
use crate::views::{Screen, department_name};
use crate::words;
use jg_protocol::jg_domain::task::Department;

const LABEL_WIDTH: f32 = 200.;
/// A label with a one-line status.
const LABEL_HEIGHT: f32 = 50.;
/// The least space between a label and the room's edge.
const EDGE: f32 = 8.;
const PAD_X: f32 = 32.;
const PAD_Y: f32 = 24.;
/// The title row and a one-line notice, each with the gap under it.
const TITLE_HEIGHT: f32 = 28. + 16.;
const NOTICE_HEIGHT: f32 = 50. + 16.;
/// How much of the room's top (the empty wall above the window) may be cut.
const MAX_CROP: f32 = 0.035;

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
        crop: f32,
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
        let y = y - crop;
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
    /// The title row with what runs, and a notice for what needs the director.
    fn header(&self, counts: [usize; 3], cx: &Context<Self>) -> (AnyElement, Option<AnyElement>) {
        let theme = cx.theme();
        let state = self.state.read(cx);
        let needs_you = state.needs_you_count(cx);
        let (first, paused) = state.project.as_ref().map_or((None, None), |project| {
            let project = project.read(cx);
            (
                project
                    .needs_you()
                    .first()
                    .map(|item| project.needs_you_title(item)),
                project.paused_summary(state.clock.offset()),
            )
        });
        let mut counts_row = div().flex().items_center().gap_4();
        for ((word, tone), count) in [
            (words::WORKING, Tone::Good),
            (words::PAUSED, Tone::Warning),
            (words::DONE, Tone::Good),
        ]
        .into_iter()
        .zip(counts)
        {
            if count > 0 {
                counts_row =
                    counts_row.child(chip(word, tone, theme).child(count_pill(count, theme)));
            }
        }
        if counts.iter().all(|&count| count == 0) {
            counts_row = counts_row.child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(words::NOTHING_RUNNING),
            );
        }
        let title = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(page_title(words::STUDIO))
            .child(counts_row)
            .into_any_element();
        let alert = if needs_you > 0 {
            let mut text = format!(
                "{}: {}",
                words::WAITING_FOR_YOU,
                first
                    .clone()
                    .unwrap_or_else(|| words::INSTALL_AGENT_TOOL.to_owned())
            );
            if needs_you > 1 {
                let _ = write!(text, " (+{} {})", needs_you - 1, words::AND_MORE);
            }
            let button = if first.is_some() {
                open_button(
                    "studio-open-needs-you",
                    words::OPEN_NEEDS_YOU,
                    Screen::NeedsYou,
                    &self.state,
                )
            } else {
                open_button(
                    "studio-open-settings",
                    words::OPEN_SETTINGS,
                    Screen::Settings,
                    &self.state,
                )
            };
            Some(
                notice(Tone::Warning, theme)
                    .id(ids::STUDIO_ALERT)
                    .role(Role::Alert)
                    .test_support()
                    .aria_label(text.clone())
                    .child(Icon::new(IconName::Inbox).size(px(16.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM)
                            .child(text),
                    )
                    .child(button)
                    .into_any_element(),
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
                    .into_any_element()
            })
        };
        (title, alert)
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
            return div().into_any_element();
        };
        let mut counts = [0; 3];
        for (status, _) in &statuses {
            match status.character {
                CharacterState::Working => counts[0] += 1,
                CharacterState::Done => counts[2] += 1,
                _ if status.line.starts_with(words::PAUSED) => counts[1] += 1,
                _ => {}
            }
        }
        let (title, alert) = self.header(counts, cx);

        // The room fills the page width. When the window is short, the empty wall above the
        // window is cut first, then the room gets smaller.
        let viewport = window.viewport_size();
        let room_w = f32::from(room_layer.width);
        let room_h = f32::from(room_layer.height);
        let free_w = f32::from(viewport.width) - crate::views::nav::WIDTH - 2. * PAD_X;
        let above = TITLE_HEIGHT + if alert.is_some() { NOTICE_HEIGHT } else { 0. };
        let free_h = f32::from(viewport.height) - 2. * PAD_Y - above;
        let scale = (free_w / room_w)
            .min(free_h / (room_h * (1. - MAX_CROP)))
            .max(0.1);
        let (room_width, full_height) = (room_w * scale, room_h * scale);
        let crop = (full_height - free_h).clamp(0., full_height * MAX_CROP);
        let room_height = full_height - crop;

        let theme = cx.theme().clone();
        let mut room = div()
            .relative()
            .w(px(room_width))
            .h(px(room_height))
            .flex_none()
            .overflow_hidden()
            .border_1()
            .border_color(theme.muted_foreground.opacity(0.3));
        for image in self.store.room() {
            room = room.child(
                img(image.clone())
                    .absolute()
                    .top(px(-crop))
                    .left_0()
                    .w(px(room_width))
                    .h(px(full_height))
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
                    .bg(theme.background.opacity(0.6)),
            );
        }

        for (slot, (&department, (status, tone))) in DEPARTMENTS.iter().zip(&statuses).enumerate() {
            let Some((character, [x, y])) =
                self.spot(slot, department, status.character, scale, crop, window)
            else {
                continue;
            };
            // The label is centred on the figure, and narrower near the room's edges.
            let half = (LABEL_WIDTH / 2.)
                .min(x - EDGE)
                .min(room_width - x - EDGE)
                .max(40.);
            room = room.child(character).child(
                div()
                    .absolute()
                    .left(px(x - half))
                    .top(px((y + 4.).min(room_height - LABEL_HEIGHT - 4.)))
                    .w(px(2. * half))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id(SharedString::from(ids::status(department)))
                            .role(Role::Status)
                            .test_support()
                            .aria_label(status.line.clone())
                            .max_w_full()
                            .min_w_0()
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
                                    .flex()
                                    .items_center()
                                    .gap_0p5()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(department_name(department))
                                    .child(
                                        Icon::new(IconName::ChevronRight)
                                            .size(px(12.))
                                            .text_color(theme.muted_foreground),
                                    ),
                            )
                            .child(
                                div()
                                    .max_w_full()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(dot(*tone, &theme))
                                    .child(div().min_w_0().truncate().child(status.line.clone())),
                            ),
                    ),
            );
        }
        div()
            .id("studio")
            .size_full()
            .overflow_y_scroll()
            .px(px(PAD_X))
            .py(px(PAD_Y))
            .flex()
            .flex_col()
            .gap_4()
            .child(div().w(px(room_width)).child(title))
            .children(alert.map(|alert| div().w(px(room_width)).child(alert)))
            .child(room)
            .into_any_element()
    }
}
