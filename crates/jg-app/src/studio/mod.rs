//! The studio: the room, and one character with a status line per department.
//! Clicking a character opens its department.

pub mod character;
mod preview;
pub mod sprites;
mod visits;

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Task, TestSupportExt as _, Window, div, img, px,
};

use crate::clock::AnimationClock;
use crate::ids;
use crate::models::AppState;
use crate::models::project::{CharacterState, DEPARTMENTS, DepartmentStatus, StatusFlag};
use crate::studio::character::Character;
use crate::studio::sprites::{Manifest, SpriteStore};
use crate::views::director::{Bindings, Controls, WebBuild};
use crate::views::parts::needs_you_icon;
use crate::views::parts::{Tone, banner, dot, open_button, page_title, status_tone};
use crate::views::{Screen, department_name};
use crate::words;
use jg_protocol::jg_domain::task::Department;

const PAD: f32 = 16.;
const HEADER: f32 = 64.;
const BANNER: f32 = 88.;
const PLATE_HEIGHT: f32 = 30.;
// Leave some wall above the arch even when the window is short.
const MAX_CROP: f32 = 0.105;
const HORIZON: f32 = 260.;
/// Edge colours measured by tools/art/blender/room.py.
const DAY: (u32, u32) = (0x00fd_e8dd, 0x00e8_a879);
const NIGHT: (u32, u32) = (0x0075_6f84, 0x0078_625e);

pub struct StudioView {
    state: Entity<AppState>,
    bindings: Bindings,
    store: SpriteStore,
    project: Option<jg_protocol::jg_domain::common::ProjectId>,
    characters: Vec<Character>,
    visits: visits::Visits,
    previews: [preview::Preview; 2],
    clock: AnimationClock,
    reduce_motion: bool,
    _ticker: Option<Task<()>>,
}

impl StudioView {
    pub fn new(state: Entity<AppState>, bindings: Bindings, cx: &mut Context<Self>) -> Self {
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
                    if this
                        .update(cx, |view, cx| {
                            if !view.reduce_motion {
                                cx.notify();
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
        });
        Self {
            state,
            bindings,
            store,
            project: None,
            characters: Vec::new(),
            visits: visits::Visits::default(),
            previews: Default::default(),
            clock,
            reduce_motion: false,
            _ticker: ticker,
        }
    }
}

impl StudioView {
    fn visit(
        &mut self,
        statuses: &[(DepartmentStatus, Tone); DEPARTMENTS.len()],
    ) -> Option<visits::VisitFrame> {
        let settled = std::array::from_fn(|slot| {
            let status = &statuses[slot].0;
            (self.characters[slot].settled(status.character)
                && (status.line == words::IDLE || status.character == CharacterState::Working))
                .then_some(status.character)
        });
        let quiet = statuses
            .iter()
            .all(|(s, _)| s.character != CharacterState::Waiting);
        let clock = self.clock;
        self.visits.sample(
            &self.store.manifest,
            clock.ms(),
            quiet && !self.reduce_motion && !clock.is_pinned(),
            settled,
        )
    }

    /// Keep the sprite and its label in a single focus and click target.
    fn spot(
        &mut self,
        slot: usize,
        status: &DepartmentStatus,
        tone: Tone,
        layout: &RoomLayout,
        window: &mut Window,
        theme: &Theme,
    ) -> Option<Button> {
        let department = DEPARTMENTS[slot];
        let spec = self.store.manifest.character(department.as_str())?.clone();
        let (clock, still) = (self.clock, self.reduce_motion);
        let (animation, index, anchor) =
            if let Some(visit) = layout.visit.as_ref().filter(|v| v.guest == slot) {
                let clip = &spec.loops[visit.clip];
                (clip, visit.index, clip.path[visit.index])
            } else {
                self.characters[slot].sample(
                    &spec,
                    status.character,
                    clock.ms(),
                    clock.is_pinned(),
                    still,
                )?
            };
        let scale = layout.scale;
        let size = spec.display_size * scale;
        let [x, y] = anchor.map(|value| value * scale);
        let y = y - layout.crop;
        let frame = self.store.frame(&spec.id, animation, index, window);
        let name = department_name(department);
        let id = SharedString::from(ids::spot(department));
        let state = self.state.clone();
        let (start, end) = layout.column(slot);
        let width = if animation.visit_host().is_some() {
            // Exclude the transparent sides of the sprite so the label stays under the visitor.
            let label = match department {
                Department::Qa | Department::Producer => 124.,
                _ => 72.,
            };
            (size * 0.6).max(label).min(size)
        } else if status.line == words::IDLE {
            size
        } else {
            ((end - start) * scale - 12.).min(208.).max(size)
        };
        let left = (x - width / 2.)
            .max(start * scale + 6.)
            .min(end * scale - width - 6.);
        let centre = x - left;
        let full = format!("{name}, {}", status.line);
        let button = Button::new(id.clone())
            .accessibility_label(full.clone())
            .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
            .group(id.clone())
            .absolute()
            .left(px(layout.left + left))
            .top(px(y - size))
            .w(px(width))
            .h(px(size + PLATE_HEIGHT - 2.))
            .flex_col()
            .justify_end()
            .cursor_pointer()
            .rounded_xl()
            .focus_visible(|s| s.border_2().border_color(theme.primary))
            .on_click(move |_, _, cx| {
                state.update(cx, |state, cx| {
                    state.show(Screen::Department(department), cx);
                });
            })
            .children(self.store.stools.get(&spec.id).and_then(|stool| {
                if animation.state == "working" {
                    return None;
                }
                let [sx, sy] = spec.loop_spec(CharacterState::Working)?.anchor?;
                Some(
                    img(stool.clone())
                        .absolute()
                        .left(px(sx * scale - left - size / 2.))
                        .top(px(sy * scale - layout.crop - y))
                        .size(px(size)),
                )
            }))
            .child(
                img(self.store.shadow.clone())
                    .absolute()
                    .left(px(centre - 42. * scale))
                    .top(px(size - 33. * scale))
                    .w(px(84. * scale))
                    .h(px(34. * scale)),
            )
            .children(frame.map(|image| {
                img(image)
                    .absolute()
                    .top_0()
                    .left(px(centre - size / 2.))
                    .size(px(size))
            }))
            .child(nameplate(department, status, tone, id, theme));
        Some(button)
    }

    fn room_motion(&self, layout: &RoomLayout, dark: bool) -> impl IntoElement {
        let scale = layout.scale;
        let seconds = if self.reduce_motion {
            0.
        } else {
            Duration::from_millis(self.clock.ms() % 60_000).as_secs_f32()
        };
        let flicker = 0.12 * (seconds * 13.).sin() + 0.07 * (seconds * 21.).cos();
        let glow = if dark { 0.75 } else { 0.32 };
        div()
            .absolute()
            .size_full()
            .child(
                img(self.store.candle.clone())
                    .absolute()
                    .left(px(layout.left + 204. * scale))
                    .top(px(493. * scale - layout.crop))
                    .size(px(72. * scale))
                    .opacity(glow + flicker),
            )
            .when(layout.testing, |layer| layer.child(arcade(layout, seconds)))
    }

    fn web_build(controls: Controls) -> impl IntoElement {
        use gpui_kit::component::{Disableable as _, button::Button as Play};
        let ready = matches!(controls.build, WebBuild::Ready(_));
        let (label, hint) = match controls.build {
            WebBuild::Unavailable => (words::PLAY_WEB, words::NO_BUILD.to_owned()),
            WebBuild::Building => (words::BUILDING, words::BUILDING.to_owned()),
            WebBuild::Ready(_) => (words::PLAY_WEB, words::BUILD_READY.to_owned()),
            WebBuild::Failed(reason) => (words::BUILD_FAILED, reason),
        };
        Play::new(ids::PLAY_WEB)
            .icon(IconName::Play)
            .label(label)
            .tooltip(hint)
            .disabled(!ready || controls.play.is_none())
            .on_click(move |_, _, cx| {
                if let Some(play) = &controls.play {
                    play((), cx);
                }
            })
    }

    fn chat_button(&self, pending: bool, theme: &Theme) -> Button {
        let chat = self.state.clone();
        Button::new(ids::TALK_TO_PEC)
            .accessibility_label(words::TALK_TO_PEC)
            .h(px(36.))
            .px_3()
            .flex_none()
            .gap_2()
            .rounded(px(11.))
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .bg(theme.primary)
            .text_color(theme.primary_foreground)
            .when(pending, |button| {
                button.bg(theme.sidebar_accent).text_color(theme.primary)
            })
            .hover(gpui_kit::Styled::shadow_md)
            .focus_visible(|s| s.border_2().border_color(theme.danger))
            .child(Icon::new(IconName::MessageSquare).size(px(16.)))
            .child(words::TALK_TO_PEC)
            .on_click(move |_, _, cx| chat.update(cx, |state, cx| state.show(Screen::Chat, cx)))
    }

    fn needs_you_button(&self, text: String, icon: IconName, theme: &Theme) -> Button {
        let state = self.state.clone();
        Button::new("studio-open-needs-you")
            .accessibility_label(format!("{}, {text}", words::OPEN_NEEDS_YOU))
            .min_w_0()
            .gap_1p5()
            .text_size(px(13.))
            .cursor_pointer()
            .text_color(theme.foreground)
            .hover(|s| s.text_color(theme.primary))
            .focus_visible(gpui_kit::Styled::underline)
            .child(Icon::new(icon).size(px(15.)))
            .child(
                div()
                    .id(ids::STUDIO_ALERT)
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(text.clone())
                    .min_w_0()
                    .truncate()
                    .child(text),
            )
            .child(Icon::new(IconName::ChevronRight).size(px(14.)))
            .on_click(move |_, _, cx| {
                state.update(cx, |state, cx| state.show(Screen::NeedsYou, cx));
            })
    }

    fn header(
        &self,
        statuses: &[(DepartmentStatus, Tone)],
        controls: Controls,
        cx: &Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let working = statuses
            .iter()
            .filter(|(s, _)| s.character == CharacterState::Working)
            .count();
        let theme = cx.theme();
        let state = self.state.read(cx);
        let project = state.project.as_ref().map(|p| p.read(cx));
        let title = project.map_or(words::STUDIO, |p| p.title()).to_owned();
        let (needs_you, summary) = controls.attention(state, cx);
        let only_tool = state.tools.none_found() && needs_you == 1;
        let paused = project.and_then(|p| p.paused_summary(state.clock.offset()));
        let mut row = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .px_1()
            .h(px(HEADER))
            .child(
                page_title(title)
                    .min_w_0()
                    .max_w(gpui_kit::relative(0.5))
                    .truncate(),
            );
        if let Some(text) = summary.filter(|_| !only_tool) {
            row = row.child(self.needs_you_button(text, needs_you_icon(project), theme));
        } else if working > 0 || (paused.is_none() && !only_tool) {
            let text = if working > 0 {
                format!("{working} {}", words::WORKING.to_lowercase())
            } else {
                words::NOTHING_RUNNING.to_owned()
            };
            row = row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .border_l_1()
                    .border_color(theme.border)
                    .pl_3()
                    .text_size(px(13.))
                    .text_color(theme.muted_foreground)
                    .child(text),
            );
        }
        row = row
            .child(div().flex_1())
            .child(Self::web_build(controls))
            .child(self.chat_button(needs_you > 0, theme));
        let alert = if only_tool {
            Some(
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
            )
        } else if needs_you == 0 {
            paused.map(|(title, body)| {
                let label = format!("{title}. {body}");
                banner(Tone::Neutral, IconName::Clock, title, Some(body), theme)
                    .id(ids::STUDIO_ALERT)
                    .role(Role::Alert)
                    .test_support()
                    .aria_label(label)
                    .into_any_element()
            })
        } else {
            None
        };
        (row.into_any_element(), alert)
    }
}

struct RoomLayout {
    scale: f32,
    crop: f32,
    left: f32,
    testing: bool,
    visit: Option<visits::VisitFrame>,
}

impl RoomLayout {
    fn column(&self, slot: usize) -> (f32, f32) {
        // Keep the entire button inside its column, even when the sprite reaches sideways.
        let split = if self.testing { 272. } else { 350. };
        let bounds = match DEPARTMENTS[slot] {
            Department::Art => (0., split),
            Department::Qa => (split, 675.),
            Department::Audio => (675., 1024.),
            Department::Story => (0., 382.),
            Department::Producer => (382., 652.),
            Department::Code => (652., 1024.),
        };
        self.visit
            .as_ref()
            .map_or(bounds, |v| v.column(slot, bounds))
    }
}

fn nameplate(
    department: Department,
    status: &DepartmentStatus,
    tone: Tone,
    id: SharedString,
    theme: &Theme,
) -> impl IntoElement {
    let idle = status.line == words::IDLE;
    let urgent = status.flag == StatusFlag::NeedsYou;
    let name = department_name(department);
    let detail = match status.character {
        CharacterState::Done | CharacterState::Working | CharacterState::Waiting
            if tone != Tone::Warning =>
        {
            status
                .line
                .split_once(": ")
                .map_or(status.line.as_str(), |(_, value)| value)
        }
        _ => status.line.as_str(),
    };
    let paper = if theme.mode.is_dark() {
        theme.popover
    } else {
        theme.background
    };
    div()
        .id(SharedString::from(ids::status(department)))
        .role(Role::Status)
        .test_support()
        .aria_label(status.line.clone())
        .max_w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap_1p5()
        .px_2p5()
        .h(px(if idle { 26. } else { PLATE_HEIGHT }))
        .rounded(px(11.))
        .shadow_sm()
        .text_size(px(12.))
        .text_color(theme.foreground)
        .bg(if idle { paper.opacity(0.86) } else { paper })
        .border_1()
        .border_color(theme.border.opacity(0.45))
        .group_hover(id, |s| s.border_color(theme.primary).shadow_md())
        .when(!idle && !urgent, |tag| tag.child(dot(tone, theme)))
        .when(urgent, |tag| {
            tag.bg(theme.danger)
                .border_color(theme.danger)
                .text_color(theme.danger_foreground)
        })
        .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(
            if idle && department == Department::Producer {
                words::PEC
            } else {
                name
            },
        ))
        .when(!idle || department == Department::Producer, |tag| {
            tag.child(
                div()
                    .min_w_0()
                    .truncate()
                    .pl_1p5()
                    .border_l_1()
                    .border_color(if urgent {
                        theme.danger_foreground.opacity(0.5)
                    } else {
                        theme.border
                    })
                    .text_color(if urgent {
                        theme.danger_foreground
                    } else {
                        theme.muted_foreground
                    })
                    .child(if idle {
                        name.to_owned()
                    } else {
                        detail.to_owned()
                    }),
            )
        })
        .when(urgent, |tag| {
            tag.child(Icon::new(IconName::ChevronRight).size(px(13.)))
        })
}

/// Project the paddles and ball onto the tilted cabinet display.
fn arcade(layout: &RoomLayout, seconds: f32) -> impl IntoElement {
    let scale = layout.scale;
    let x = 1. - 2. * (seconds % 2. - 1.).abs();
    let y = 1. - 2. * ((seconds * 1.5 + 0.5) % 2. - 1.).abs();
    let pixel = |u: f32, v: f32, h: f32, color| {
        div()
            .absolute()
            .left(px(layout.left + (360. + 0.96 * u) * scale))
            .top(px((226. - 0.15 * u + v - h / 2.) * scale - layout.crop))
            .w(px(3.5 * scale))
            .h(px(h * scale))
            .bg(gpui_kit::rgb(color))
    };
    div()
        .absolute()
        .size_full()
        .child(pixel(-18., 8. * y, 10., 0x0064_efce))
        .child(pixel(18., 8. * y, 10., 0x00ff_9689))
        .child(pixel(14. * x, 9. * y, 3.5, 0x00ff_e491))
}

// GPUI clips images to a rectangle. Mask the corners with the page colour.
fn corner_mask(width: f32, height: f32, theme: &Theme) -> impl IntoElement {
    div()
        .absolute()
        .top(px(-18.))
        .left(px(-18.))
        .w(px(width + 36.))
        .h(px(height + 36.))
        .rounded(px(36.))
        .border(px(18.))
        .border_color(theme.background)
}

impl Render for StudioView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_previews(cx.theme().mode.is_dark(), window, cx);
        let state = self.state.read(cx);
        let clock = state.clock;
        self.clock = clock;
        self.reduce_motion = state.settings.reduce_motion;
        let Some(project) = &state.project else {
            return div().into_any_element();
        };
        let project = project.read(cx);
        if self.project.as_ref() != Some(&project.id) {
            self.project = Some(project.id.clone());
            self.visits = visits::Visits::new(&self.store.manifest, clock.ms());
            self.characters = (0..DEPARTMENTS.len())
                .map(|slot| Character::new(CharacterState::Idle, slot as u64 * 5))
                .collect();
        }
        let controls = (self.bindings)(&self.state, cx);
        let statuses = DEPARTMENTS.map(|department| {
            let status = controls.status(project, department, clock.offset());
            let tone = status_tone(&status, project.department_state(department));
            (status, tone)
        });
        let (header, alert) = self.header(&statuses, controls, cx);
        let viewport = window.viewport_size();
        let room_w = f32::from(self.store.manifest.room.width);
        let room_h = f32::from(self.store.manifest.room.height);
        let frame_width = (f32::from(viewport.width) - crate::views::nav::WIDTH - 2. * PAD).max(1.);
        let above = HEADER + if alert.is_some() { BANNER } else { 0. };
        let frame_height = (f32::from(viewport.height) - PAD - above).max(320.);
        let scale = (frame_width / room_w).min(frame_height / (room_h * (1. - MAX_CROP)));
        let room_width = room_w * scale;
        let full_height = room_h * scale;
        // Centre the artwork in taller windows. Extend the plain wall and floor equally.
        let crop = if full_height < frame_height {
            (full_height - frame_height) / 2.
        } else {
            full_height - frame_height
        };
        let left = (frame_width - room_width) / 2.;
        let testing = DEPARTMENTS
            .iter()
            .zip(&statuses)
            .any(|(d, (s, _))| *d == Department::Qa && s.character == CharacterState::Working);
        let layout = RoomLayout {
            scale,
            crop,
            left,
            testing,
            visit: self.visit(&statuses),
        };
        let theme = cx.theme();
        let dark = theme.mode.is_dark();
        let (wall, floor) = if dark { NIGHT } else { DAY };
        let mut frame = div()
            .relative()
            .w(px(frame_width))
            .h(px(frame_height))
            .flex_none()
            .overflow_hidden()
            .rounded(px(18.))
            .bg(gpui_kit::rgb(floor))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(HORIZON * scale - crop))
                    .bg(gpui_kit::rgb(wall)),
            );
        for image in self.store.room(dark, window) {
            frame = frame.child(
                img(image.clone())
                    .absolute()
                    .top(px(-crop))
                    .left(px(left))
                    .w(px(room_width))
                    .h(px(full_height))
                    .object_fit(ObjectFit::Fill),
            );
        }
        frame = frame
            .child(self.pictures(&layout))
            .child(self.room_motion(&layout, dark));
        frame = frame.child(corner_mask(frame_width, frame_height, theme));
        for (slot, (status, tone)) in statuses.iter().enumerate() {
            frame = frame.children(self.spot(slot, status, *tone, &layout, window, theme));
        }
        div()
            .id("studio")
            .size_full()
            .overflow_y_scroll()
            .px(px(PAD))
            .pb(px(PAD))
            .flex()
            .flex_col()
            .child(header)
            .children(alert.map(|banner| div().min_h(px(BANNER)).flex_none().child(banner)))
            .child(frame)
            .into_any_element()
    }
}
