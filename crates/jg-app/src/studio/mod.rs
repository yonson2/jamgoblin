//! The studio: the room, and one character with a status line per department.
//! Clicking a character opens its department.

pub mod character;
pub mod sprites;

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
use crate::views::parts::needs_you_icon;
use crate::views::parts::{
    Tone, banner, chip, count_pill, dot, notice, open_button, page_title, status_tone,
};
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
/// The pause banner has a title and a sentence.
const BANNER_HEIGHT: f32 = 74.5 + 16.;
/// Extra space under a banner, so its deeper wall cut misses the wall bars.
const BANNER_GAP: f32 = 2.;
/// How much of the room's top (the empty wall above the window) may be cut.
const MAX_CROP: f32 = 0.13;
/// The room art's wall and floor colours, and the floor's top edge in room pixels. They fill the
/// frame beside a room that is narrower than the page.
const WALL: u32 = 0x00fe_f5ed;
const FLOOR: u32 = 0x00dd_bea1;
const HORIZON: f32 = 260.;
/// The state mark beside a figure's head, as a part of the figure's size.
const MARK_SIZE: f32 = 24.;
const MARK_AT: [f32; 2] = [0.74, 0.2];
/// The least width of a label, so that a short status does not give a small label.
const LABEL_MIN_WIDTH: f32 = 96.;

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
                .enumerate()
                .map(|(slot, _)| Character::new(CharacterState::Idle, slot as u64 * 5))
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
    ) -> Option<(AnyElement, [f32; 2], f32)> {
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
        let index = spec
            .loop_spec(shown.state)
            .map_or(shown.frame as usize, |spec| {
                spec.index(shown.frame, shown.blink)
            });
        let frames = self.store.frames(&spec.id, shown.state);
        let frame = frames.get(index).or_else(|| frames.first()).cloned();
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
        Some((element.into_any_element(), [x, y], size))
    }
}

impl StudioView {
    /// The title row with what runs, and a notice for what needs the director.
    /// The alert is a one-line notice, or a banner with a title and a sentence (`true`).
    #[allow(clippy::too_many_lines, reason = "one element tree")]
    fn header(
        &self,
        counts: [usize; 2],
        cx: &Context<Self>,
    ) -> (AnyElement, Option<(AnyElement, bool)>) {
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
        for ((word, tone), count) in [(words::WORKING, Tone::Good), (words::PAUSED, Tone::Warning)]
            .into_iter()
            .zip(counts)
        {
            if count > 0 {
                counts_row =
                    counts_row.child(chip(word, tone, theme).child(count_pill(count, theme)));
            }
        }
        if counts.iter().all(|&count| count == 0) && needs_you == 0 && paused.is_none() {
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
        let alert = if needs_you == 1 && first.is_none() {
            // Only the agent tool is missing: the same banner as the department pages.
            Some((
                banner(
                    Tone::Warning,
                    IconName::TriangleAlert,
                    words::NO_AGENT_TOOL,
                    Some(words::WORK_CANNOT_START.to_owned()),
                    theme,
                )
                .id(ids::STUDIO_ALERT)
                .role(Role::Alert)
                .test_support()
                .aria_label(words::NO_AGENT_TOOL)
                .child(open_button(
                    "studio-open-settings",
                    words::OPEN_SETTINGS,
                    Screen::Settings,
                    &self.state,
                ))
                .into_any_element(),
                true,
            ))
        } else if needs_you > 0 {
            let text = state.needs_you_text(cx).unwrap_or_default();
            let icon = needs_you_icon(state.project.as_ref().map(|project| project.read(cx)));
            Some((
                notice(Tone::Warning, theme)
                    .id(ids::STUDIO_ALERT)
                    .role(Role::Alert)
                    .test_support()
                    .aria_label(text.clone())
                    .child(Icon::new(icon).size(px(16.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM)
                            .child(text),
                    )
                    .child(open_button(
                        "studio-open-needs-you",
                        words::OPEN_NEEDS_YOU,
                        Screen::NeedsYou,
                        &self.state,
                    ))
                    .into_any_element(),
                false,
            ))
        } else {
            paused.map(|(title, body)| {
                (
                    banner(
                        Tone::Neutral,
                        IconName::Clock,
                        title.clone(),
                        Some(body.clone()),
                        theme,
                    )
                    .id(ids::STUDIO_ALERT)
                    .role(Role::Alert)
                    .test_support()
                    .aria_label(format!("{title}. {body}"))
                    .into_any_element(),
                    true,
                )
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
                        let tone = status_tone(&status, project.department_state(department));
                        (status, tone)
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        let Some(room_layer) = self.store.manifest.room.layers.first().cloned() else {
            return div().into_any_element();
        };
        let mut counts = [0; 2];
        for (status, _) in &statuses {
            match status.character {
                CharacterState::Working => counts[0] += 1,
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
        let (above, scale_above) = match &alert {
            None => (TITLE_HEIGHT, TITLE_HEIGHT),
            Some((_, false)) => (TITLE_HEIGHT + NOTICE_HEIGHT, TITLE_HEIGHT + NOTICE_HEIGHT),
            // A taller banner cuts more wall, so the figures keep the size they have with a notice.
            Some((_, true)) => (
                TITLE_HEIGHT + BANNER_HEIGHT + BANNER_GAP,
                TITLE_HEIGHT + NOTICE_HEIGHT,
            ),
        };
        let free_h = f32::from(viewport.height) - 2. * PAD_Y - above;
        let scale_h = f32::from(viewport.height) - 2. * PAD_Y - scale_above;
        let scale = (free_w / room_w)
            .min(scale_h / (room_h * (1. - MAX_CROP)))
            .max(0.1);
        let (room_width, full_height) = (room_w * scale, room_h * scale);
        let crop = (full_height - free_h).max(0.);
        let room_height = full_height - crop;
        // The frame has the same width in every state; the room is centred in it.
        let frame_width = free_w.max(room_width);
        let frame_height = free_h.max(room_height);
        let left = (frame_width - room_width) / 2.;

        let theme = cx.theme().clone();
        let banner_gap = if matches!(alert, Some((_, true))) {
            BANNER_GAP
        } else {
            0.
        };
        let mut frame = div()
            .relative()
            .mt(px(banner_gap))
            .w(px(frame_width))
            .h(px(frame_height))
            .flex_none()
            .overflow_hidden()
            .rounded_lg()
            .bg(gpui_kit::rgb(FLOOR))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(HORIZON * scale - crop))
                    .bg(gpui_kit::rgb(WALL)),
            );
        let mut room = div()
            .absolute()
            .top_0()
            .left(px(left))
            .w(px(room_width))
            .h(px(room_height));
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
        frame = frame.child(room);
        if theme.mode.is_dark() {
            // The cream room would glare in a dark window.
            frame = frame.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded_lg()
                    .bg(theme.background.opacity(0.6)),
            );
        }
        // Clipping is square, so a ring in the page colour covers what shows past the round
        // corners: its inner edge has the frame's radius. The edge then goes over every layer.
        frame = frame.child(
            div()
                .absolute()
                .top(px(-8.))
                .left(px(-8.))
                .w(px(frame_width + 16.))
                .h(px(frame_height + 16.))
                .rounded(px(16.))
                .border(px(8.))
                .border_color(theme.background),
        );
        frame = frame.child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded_lg()
                .border_1()
                .border_color(theme.input),
        );

        for (slot, (&department, (status, tone))) in DEPARTMENTS.iter().zip(&statuses).enumerate() {
            let paused = status.line.starts_with(words::PAUSED);
            let Some((character, [x, y], size)) =
                self.spot(slot, department, status.character, scale, crop, window)
            else {
                continue;
            };
            let mark = state_mark(status.character, paused, &theme).map(|mark| {
                mark.absolute()
                    .left(px(left + x - size / 2. + MARK_AT[0] * size - MARK_SIZE / 2.))
                    .top(px(y - size + MARK_AT[1] * size - MARK_SIZE / 2.))
            });
            let x = left + x;
            // The label is centred on the figure, and narrower near the room's edges.
            let half = (LABEL_WIDTH / 2.)
                .min(x - EDGE)
                .min(left + room_width - x - EDGE)
                .max(LABEL_MIN_WIDTH / 2.);
            frame = frame.child(div().absolute().left(px(left)).top_0().child(character));
            frame = frame.children(mark).child(
                div()
                    .absolute()
                    .left(px(x - half))
                    .top(px((y + 4.).min(frame_height - LABEL_HEIGHT - 4.)))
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
                            .min_w(px(LABEL_MIN_WIDTH))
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
            .child(div().w(px(frame_width)).child(title))
            .children(alert.map(|(alert, _)| div().w(px(frame_width)).child(alert)))
            .child(frame)
            .into_any_element()
    }
}

/// A round mark beside a figure's head: what the figure does, in a shape and a colour.
fn state_mark(
    character: CharacterState,
    paused: bool,
    theme: &gpui_kit::component::theme::Theme,
) -> Option<gpui_kit::Div> {
    let dark = theme.mode.is_dark();
    // Light amber is too pale on the floor, so the pause mark uses a deeper amber in light mode.
    let amber = if dark {
        theme.warning
    } else {
        gpui_kit::hsla(theme.warning.h, theme.warning.s, 0.32, 1.)
    };
    let (icon, fill, colour) = match character {
        CharacterState::Idle => return None,
        CharacterState::Waiting if paused => (None, theme.popover, amber),
        CharacterState::Waiting => (Some(IconName::Inbox), theme.danger, theme.danger_foreground),
        CharacterState::Working => (
            Some(IconName::Ellipsis),
            theme.primary,
            theme.primary_foreground,
        ),
        CharacterState::Done => (Some(IconName::Check), theme.popover, theme.primary),
    };
    let edge = if fill != theme.popover && dark {
        // A light ring keeps a filled mark apart from the dimmed room.
        theme.foreground
    } else if fill == theme.popover {
        colour
    } else {
        fill
    };
    let mark = div()
        .size(px(MARK_SIZE))
        .rounded_full()
        .border_2()
        .border_color(edge)
        .bg(fill)
        .flex()
        .items_center()
        .justify_center();
    Some(match icon {
        Some(icon) => mark.child(Icon::new(icon).size(px(14.)).text_color(colour)),
        // Two solid bars: the pause sign.
        None => mark
            .gap(px(3.))
            .child(div().w(px(3.)).h(px(10.)).rounded_sm().bg(colour))
            .child(div().w(px(3.)).h(px(10.)).rounded_sm().bg(colour)),
    })
}
