//! What the game is made of: its pictures and sounds, and the director's answer about the files
//! that nobody knows the usage rights of.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Corners, Div, Entity, FontWeight, ImageSource,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render, RenderImage, Rgba,
    Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Task, TestSupportExt as _, Window, div, img, px, rgb,
};
use image::RgbaImage;
use image::imageops::{self, FilterType};
use jg_protocol::jg_domain::asset::{AssetEntry, BlockerReason, StampedBy};
use jg_protocol::jg_domain::common::{Entry, RelPath};
use rodio::{Decoder, Source as _};

use crate::audio::{Audio, AudioStatus, Playback, TICK};
use crate::models::AppState;
use crate::models::project::{MediaKind, ProjectModel, media_kind};
use crate::theme::{INK, Look};
use crate::views::bar::bar;
use crate::views::director::Bindings;
use crate::views::kit::motion::{Glide, enter, fade, part};
use crate::views::kit::{
    Ink, InkButton, Pose, card, choice, choices, crew, framed, icon, room, soft_edge, soft_foot,
    title,
};
use crate::views::{Screen, department_name};
use crate::{ids, words};

const SIDE: f32 = 48.;
const GAP: f32 = 22.;
const PICTURE: f32 = 150.;
/// The tiles of one row, in a wide window and in a narrow one.
const ROW: (f32, f32) = (5., 4.);
const WIDE: f32 = 1100.;
/// A tile draws a picture in this many pixels.
const PIXELS: u32 = 640;
/// Pixel art of this size stays sharp.
const TINY: u32 = 128;
/// A picture with at least this shape, and music, have two places.
const PANORAMA: f32 = 1.7;
const MUSIC: Duration = Duration::from_secs(10);
/// The bars of a sound with two places. One place shows half of them.
const BARS: usize = 30;
const GOBLIN: f32 = 124.;
/// Behind a picture that has no ground of its own.
const GROUNDS: [u32; 4] = [0x0035_488a, 0x008c_c03c, 0x007c_4fb5, 0x001f_7a8c];
const MUSIC_GROUND: u32 = 0x00fb_b269;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    Everything,
    Pictures,
    Sounds,
}

enum Part {
    /// It is on its way, or the app cannot read it.
    Blank,
    Picture {
        image: Arc<RenderImage>,
        panorama: bool,
        /// The game shows through its corner.
        cut_out: bool,
    },
    Sound {
        /// The loudest place of each bar, from 0 to 1.
        bars: Vec<f32>,
        length: Duration,
    },
}

pub struct PartsView {
    state: Entity<AppState>,
    audio: Audio,
    bindings: Bindings,
    shows: Shows,
    /// By the hash of the content, so a new picture shows.
    parts: HashMap<String, Part>,
    playback: Option<Playback>,
    /// Why a sound did not play.
    silent: Option<(RelPath, &'static str)>,
    /// The part that the bar asks about.
    asks: Option<RelPath>,
    scroll: ScrollHandle,
    _ticker: Option<Task<()>>,
}

impl PartsView {
    pub fn new(
        state: Entity<AppState>,
        audio: Audio,
        bindings: Bindings,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&state, |view, _, cx| {
            view.load(cx);
            cx.notify();
        })
        .detach();
        let ticker = (audio.status() == AudioStatus::Ready).then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    let alive = this.update(cx, |view, cx| {
                        let now = view.audio.playback();
                        if now != view.playback {
                            view.playback = now;
                            cx.notify();
                        }
                    });
                    if alive.is_err() {
                        break;
                    }
                }
            })
        });
        let mut view = Self {
            state,
            audio,
            bindings,
            shows: Shows::Everything,
            parts: HashMap::new(),
            playback: None,
            silent: None,
            asks: None,
            scroll: ScrollHandle::new(),
            _ticker: ticker,
        };
        view.load(cx);
        view
    }

    /// Lets go of the pictures and the sound. The root calls it when the screen closes.
    pub fn release(&mut self, window: &mut Window) {
        self.audio.stop();
        for (_, part) in self.parts.drain() {
            if let Part::Picture { image, .. } = part {
                let _ = window.drop_image(image);
            }
        }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let Some(project) = &state.project else {
            return;
        };
        let project = project.read(cx);
        let assets = project.game_files();
        let new: Vec<(RelPath, String, MediaKind)> = assets
            .filter_map(|asset| {
                let kind = media_kind(asset.media.as_str())?;
                Some((asset.media.clone(), asset.content_hash.to_string(), kind))
            })
            .filter(|(_, hash, _)| !self.parts.contains_key(hash))
            .collect();
        for (path, hash, kind) in new {
            let bytes = state.source.read_blob(&project.id, &path);
            self.parts.insert(hash.clone(), Part::Blank);
            cx.spawn(async move |this, cx| {
                let Ok(bytes) = bytes.await else { return };
                let read = cx.background_executor().spawn(async move {
                    match kind {
                        MediaKind::Image => picture(&bytes),
                        MediaKind::Sound => sound(bytes),
                    }
                });
                let Some(part) = read.await else { return };
                let _ = this.update(cx, |view, cx| {
                    view.parts.insert(hash, part);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn listen(&mut self, path: RelPath, cx: &mut Context<Self>) {
        self.silent = None;
        match &self.playback {
            Some(now) if now.path == path && !now.paused => return self.audio.pause(),
            Some(now) if now.path == path => return self.audio.resume(),
            _ => {}
        }
        if self.audio.status() == AudioStatus::NoDevice {
            self.silent = Some((path, words::NO_AUDIO_DEVICE));
            cx.notify();
            return;
        }
        let state = self.state.read(cx);
        let Some(project) = &state.project else {
            return;
        };
        let bytes = state.source.read_blob(&project.read(cx).id, &path);
        cx.spawn(async move |this, cx| {
            let bytes = bytes.await;
            let _ = this.update(cx, |view, cx| {
                if let Ok(bytes) = bytes {
                    view.audio.play(path, bytes);
                } else {
                    view.silent = Some((path, words::CANNOT_PLAY));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn head(&self, look: &Look, cx: &Context<Self>) -> Div {
        let word = |shows: Shows, id: &'static str, label: &'static str| {
            choice(id, label, self.shows == shows, look).on_click(cx.listener(
                move |view, _, _, cx| {
                    view.shows = shows;
                    cx.notify();
                },
            ))
        };
        div()
            .flex_none()
            .pt(px(6.))
            .pb(px(18.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(14.))
            .child(title(words::MADE_OF, 38.))
            .child(choices(
                [
                    word(Shows::Everything, "parts-all", words::EVERYTHING),
                    word(Shows::Pictures, "parts-pictures", words::PICTURES),
                    word(Shows::Sounds, "parts-sounds", words::SOUNDS),
                ],
                look,
            ))
    }

    fn tile(
        &self,
        index: usize,
        asset: &AssetEntry,
        unit: f32,
        project: &ProjectModel,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let path = &asset.media;
        let part = self.parts.get(asset.content_hash.as_str());
        let two = match part {
            Some(Part::Picture { panorama, .. }) => *panorama,
            Some(Part::Sound { length, .. }) => *length >= MUSIC,
            _ => false,
        };
        let width = if two { 2. * unit + GAP } else { unit };
        let frame = div()
            .relative()
            .w_full()
            .h(px(PICTURE))
            .border_3()
            .border_color(look.line)
            .rounded(px(20.))
            .shadow(super::kit::drop_shadow(5., look.shade));
        let frame = match part {
            Some(Part::Picture { image, cut_out, .. }) => {
                let source = ImageSource::from(image.clone());
                if *cut_out {
                    frame
                        .bg(rgb(GROUNDS[index % GROUNDS.len()]))
                        // A picture in the flow takes the height of its own shape.
                        .child(
                            div().absolute().inset(px(14.)).child(
                                img(source)
                                    .absolute()
                                    .size_full()
                                    .object_fit(ObjectFit::Contain),
                            ),
                        )
                } else {
                    frame.child(framed(source, Corners::all(px(17.))))
                }
                .into_any_element()
            }
            Some(Part::Sound { bars, .. }) => self
                .sound(path, bars, two, look, cx)
                .size_full()
                .map(|sound| frame.child(sound))
                .into_any_element(),
            _ => frame.bg(look.wall_2).into_any_element(),
        };
        // The picture comes when it is read.
        let read = !matches!(part, None | Some(Part::Blank));
        let frame = fade(
            SharedString::from(format!("read-{read}")),
            0,
            div().child(frame),
        );
        let name = name(asset);
        let tile = div()
            .id(SharedString::from(ids::asset(path)))
            .role(Role::Group)
            .test_support()
            .aria_label(format!("{name}. {}", line(asset, part, project)))
            .w(px(width))
            .child(frame)
            .child(
                div()
                    .mt(px(12.))
                    .truncate()
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .child(name),
            )
            .child(self.line(asset, part, project, look, cx));
        let id = SharedString::from(format!("tile-{path}"));
        let order = u8::try_from(index.min(10)).unwrap_or(0);
        Glide::new(id.clone(), enter(id, order, div().child(tile))).into_any_element()
    }

    /// What it is and who made it, or the question about it.
    fn line(
        &self,
        asset: &AssetEntry,
        part: Option<&Part>,
        project: &ProjectModel,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let small = |line: Div| line.text_size(px(14.)).line_height(px(18.));
        if let Some((path, why)) = &self.silent
            && *path == asset.media
        {
            return small(div())
                .id(SharedString::from(ids::sound_status(path)))
                .role(Role::Status)
                .test_support()
                .aria_label(*why)
                .text_color(look.soft)
                .child(*why)
                .into_any_element();
        }
        let text = line(asset, part, project);
        if !can_answer(asset) {
            return small(div())
                .text_color(look.soft)
                .child(text)
                .into_any_element();
        }
        let (path, focus) = (asset.media.clone(), look.jam_text);
        let ask = Button::new(SharedString::from(ids::part_question(&path)))
            .accessibility_label(text.clone())
            .mx(px(-6.))
            .my(px(-2.))
            .px(px(4.))
            .border_2()
            .border_color(gpui_kit::transparent_black())
            .rounded(px(8.))
            .focus_visible(move |style| style.border_color(focus))
            .cursor_pointer()
            .on_click(cx.listener(move |view, _, _, cx| {
                view.asks = Some(path.clone());
                cx.notify();
            }))
            .child(
                small(div())
                    .text_color(look.jam_text)
                    .font_weight(FontWeight::BOLD)
                    .child(text),
            );
        div().flex().child(ask).into_any_element()
    }

    /// The sound as bars. A click plays it, and the bars that you heard are dark.
    fn sound(
        &self,
        path: &RelPath,
        bars: &[f32],
        two: bool,
        look: &Look,
        cx: &Context<Self>,
    ) -> Button {
        let now = self.playback.as_ref().filter(|now| now.path == *path);
        let heard = now.map_or(1., |now| {
            let total = now.total.map_or(0., |total| total.as_secs_f32());
            now.position.as_secs_f32() / total.max(0.01)
        });
        let plays = now.is_some_and(|now| !now.paused);
        let label = if plays { words::PAUSE } else { words::PLAY };
        let ground: Rgba = if two { rgb(MUSIC_GROUND) } else { look.mint };
        let bars: Vec<f32> = bars
            .chunks(if two { 1 } else { 2 })
            .map(|bars| bars.iter().copied().fold(0., f32::max))
            .collect();
        let count = u16::try_from(bars.len()).map_or(1., f32::from);
        let mut at = 0.;
        let bars: Vec<Div> = bars
            .into_iter()
            .map(|loud| {
                let dark = at / count < heard;
                at += 1.;
                div()
                    .flex_none()
                    .w(px(6.))
                    .h(px(8. + 60. * loud))
                    .rounded(px(3.))
                    .bg(Rgba {
                        a: if dark { 1. } else { 0.3 },
                        ..INK
                    })
            })
            .collect();
        let (focus, path) = (look.jam_text, path.clone());
        Button::new(SharedString::from(ids::play(&path)))
            .accessibility_label(format!("{label} {path}"))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(5.))
            .rounded(px(17.))
            .border_2()
            .border_color(gpui_kit::transparent_black())
            .bg(ground)
            .cursor_pointer()
            .focus_visible(move |style| style.border_color(focus))
            .on_click(cx.listener(move |view, _, _, cx| view.listen(path.clone(), cx)))
            .children(bars)
            .child(div().absolute().left(px(10.)).bottom(px(10.)).child(icon(
                if plays { Ink::Pause } else { Ink::Play },
                20.,
                INK,
            )))
    }

    /// What the director must say about the usage rights.
    fn rights(
        &self,
        project: &ProjectModel,
        look: &Look,
        cx: &Context<Self>,
    ) -> Option<(String, Div)> {
        let files: Vec<&AssetEntry> = project.game_files().collect();
        let open: Vec<&&AssetEntry> = files.iter().filter(|asset| nobody_knows(asset)).collect();
        let lost: Vec<String> = files
            .iter()
            .filter(|asset| asset.reason.is_some() && !asset.is_demo() && !nobody_knows(asset))
            .map(|asset| asset.media.to_string())
            .collect();
        let asks = files
            .iter()
            .find(|asset| self.asks.as_ref() == Some(&asset.media) && can_answer(asset));
        let (head, text, buttons) = if let Some(asset) = asks {
            let answer = |id, label, yours: bool| {
                let path = asset.media.clone();
                InkButton::new(id, label).on_click(cx.listener(move |view, _, _, cx| {
                    view.asks = None;
                    let path = path.clone();
                    view.state
                        .update(cx, |state, cx| state.answer_rights(path, yours, cx));
                    cx.notify();
                }))
            };
            (
                format!("{}: {}", file_name(asset), words::MAY_YOU_SELL),
                words::MAY_YOU_SELL_TEXT.to_owned(),
                vec![
                    answer(ids::RIGHTS_NO, words::NO, false),
                    answer(ids::RIGHTS_YES, words::YES, true).jam(),
                ],
            )
        } else if let Some(first) = open.first() {
            let path = first.media.clone();
            let now = InkButton::new(ids::ANSWER_NOW, words::ANSWER_NOW)
                .jam()
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.asks = Some(path.clone());
                    cx.notify();
                }));
            let head = match open.len() {
                1 => words::ONE_PART_ASKS.to_owned(),
                count => format!("{count} {}", words::PARTS_ASK),
            };
            (head, words::ANSWER_TO_SHARE.to_owned(), vec![now])
        } else if !lost.is_empty() {
            let send = (self.bindings)(&self.state, cx).send;
            let (state, disabled) = (self.state.clone(), send.is_none());
            let head = match lost.len() {
                1 => words::ONE_PART_LOST.to_owned(),
                count => format!("{count} {}", words::PARTS_LOST),
            };
            let said = format!("{}\n\n- {}", words::MAKE_NEW_PARTS, lost.join("\n- "));
            let pec = InkButton::new(ids::RIGHTS_ASK_PEC, words::ASK_PEC)
                .icon(Ink::Send)
                .jam()
                .disabled(disabled)
                .on_click(move |_, _, cx| {
                    if let Some(send) = &send {
                        send(said.clone(), cx);
                        state.update(cx, |state, cx| state.show(Screen::Play, cx));
                    }
                });
            (head, words::PEC_CAN_MAKE_NEW.to_owned(), vec![pec])
        } else {
            return None;
        };
        Some((head.clone(), rights_bar(head, text, buttons, look)))
    }
}

fn rights_bar(head: String, text: String, buttons: Vec<InkButton>, look: &Look) -> Div {
    let words = div()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .font_weight(FontWeight::EXTRA_BOLD)
                .line_clamp(2)
                .child(head.clone()),
        )
        .child(div().text_color(look.soft).child(text));
    let bar = card(look)
        .size_full()
        .bg(look.cloth)
        .pl(px(121.))
        .pr(px(20.))
        .child(
            div()
                .id(ids::RIGHTS_BAR)
                .role(Role::Group)
                .test_support()
                .aria_label(head)
                .size_full()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(words)
                .children(buttons),
        );
    // GPUI draws a border over the children, so the goblin stands beside the bar, not in it.
    div()
        .relative()
        .flex_none()
        .mx(px(SIDE))
        .mb(px(24.))
        .mt(px(44.))
        .h(px(82.))
        .child(bar)
        .child(
            crew(Pose::Check, GOBLIN, false)
                .absolute()
                .left(px(21.))
                .bottom(px(3.)),
        )
}

/// The director's answer decides about it, or did.
fn can_answer(asset: &AssetEntry) -> bool {
    let rights = asset.rights.as_ref().and_then(Entry::ok);
    let said = rights.is_some_and(|record| record.stamped_by == StampedBy::Director);
    nobody_knows(asset) || (said && asset.reason == Some(BlockerReason::NotCommercial))
}

fn nobody_knows(asset: &AssetEntry) -> bool {
    matches!(
        asset.reason,
        Some(BlockerReason::NoRecord | BlockerReason::StaleRecord | BlockerReason::RightsUnknown)
    )
}

fn file_name(asset: &AssetEntry) -> String {
    let path = asset.media.as_str();
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

/// `knight-idle.png` is "Knight idle". A file that nobody knows keeps its name.
fn name(asset: &AssetEntry) -> String {
    let file = file_name(asset);
    if nobody_knows(asset) {
        return file;
    }
    let stem = file.split('.').next().unwrap_or(&file);
    let words = stem.replace(['-', '_'], " ");
    let mut letters = words.trim().chars();
    letters.next().map_or(file.clone(), |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn line(asset: &AssetEntry, part: Option<&Part>, project: &ProjectModel) -> String {
    if nobody_knows(asset) {
        return words::MAY_YOU_USE.to_owned();
    }
    if asset.is_demo() {
        return words::ONLY_FOR_NOW.to_owned();
    }
    if can_answer(asset) {
        return words::YOU_SAID_NO.to_owned();
    }
    if asset.reason.is_some() {
        return words::PLACEHOLDER.to_owned();
    }
    let kind = match part {
        Some(Part::Sound { length, .. }) if *length >= MUSIC => {
            let seconds = length.as_secs();
            format!("{}, {}:{:02}", words::MUSIC, seconds / 60, seconds % 60)
        }
        _ if media_kind(asset.media.as_str()) == Some(MediaKind::Sound) => words::SOUND.to_owned(),
        _ => words::PICTURE.to_owned(),
    };
    let task = asset.sidecar.as_ref().and_then(Entry::ok);
    let task = task.and_then(|sidecar| sidecar.task);
    let who = project.tasks().find(|other| Some(other.id) == task);
    match who {
        Some(task) => format!("{kind}, {} {}", words::BY, department_name(task.department)),
        None => kind,
    }
}

fn picture(bytes: &[u8]) -> Option<Part> {
    let mut picture = without_edge(image::load_from_memory(bytes).ok()?.into_rgba8());
    let (width, height) = picture.dimensions();
    let long = width.max(height).max(1);
    if long <= TINY {
        let scale = PIXELS / 2 / long;
        picture = imageops::resize(&picture, width * scale, height * scale, FilterType::Nearest);
    } else if long > PIXELS {
        let side = |side: u32| (side * PIXELS / long).max(1);
        picture = imageops::thumbnail(&picture, side(width), side(height));
    }
    let cut_out = picture.pixels().any(|pixel| pixel.0[3] < 250);
    let size = picture.dimensions();
    for pixel in picture.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let image = crate::models::stage::image(size.0, size.1, picture.into_raw())?;
    Some(Part::Picture {
        image,
        panorama: super::stage::ratio(width, height.max(1)) >= PANORAMA && !cut_out,
        cut_out,
    })
}

/// Cuts the empty edge off, so a small thing on a large empty sheet is not small in its tile.
fn without_edge(picture: RgbaImage) -> RgbaImage {
    let there = picture
        .enumerate_pixels()
        .filter(|(_, _, pixel)| pixel.0[3] > 8);
    let around = there.fold(None, |around, (x, y, _)| {
        let (left, top, right, bottom) = around.unwrap_or((x, y, x, y));
        Some((left.min(x), top.min(y), right.max(x), bottom.max(y)))
    });
    let Some((left, top, right, bottom)) = around else {
        return picture;
    };
    imageops::crop_imm(&picture, left, top, right - left + 1, bottom - top + 1).to_image()
}

fn sound(bytes: Vec<u8>) -> Option<Part> {
    /// The samples of one step. A bar is at least one step.
    const STEP: usize = 1024;
    let source = Decoder::try_from(Cursor::new(bytes)).ok()?;
    let each_second =
        f64::from(u32::from(source.sample_rate())) * f64::from(u16::from(source.channels()));
    let mut steps = Vec::new();
    let (mut loudest, mut samples) = (0_f32, 0_usize);
    for sample in source {
        loudest = loudest.max(sample.abs());
        samples += 1;
        if samples.is_multiple_of(STEP) {
            steps.push(std::mem::take(&mut loudest));
        }
    }
    steps.push(loudest);
    let top = steps.iter().copied().fold(0.01, f32::max);
    let bars = (0..BARS).map(|bar| {
        let from = bar * steps.len() / BARS;
        let to = ((bar + 1) * steps.len() / BARS).max(from + 1);
        steps[from..to].iter().copied().fold(0., f32::max) / top
    });
    let bars = bars.collect();
    #[expect(clippy::cast_precision_loss, reason = "a length for the eye")]
    let length = Duration::from_secs_f64(samples as f64 / each_second.max(1.));
    Some(Part::Sound { bars, length })
}

impl Render for PartsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let Some(project) = self.state.read(cx).project.clone() else {
            return div();
        };
        let project = project.read(cx);
        let controls = (self.bindings)(&self.state, cx);
        let width = f32::from(window.viewport_size().width);
        let count = if width >= WIDE { ROW.0 } else { ROW.1 };
        let unit = ((width - 2. * SIDE - GAP * (count - 1.)) / count).floor();
        let shows = |asset: &&AssetEntry| {
            // The same icon in each size that a phone wants.
            !asset.media.is_in("game/mobile")
                && matches!(
                    (self.shows, media_kind(asset.media.as_str())),
                    (Shows::Everything, Some(_))
                        | (Shows::Pictures, Some(MediaKind::Image))
                        | (Shows::Sounds, Some(MediaKind::Sound))
                )
        };
        let tiles: Vec<AnyElement> = project
            .game_files()
            .filter(shows)
            .enumerate()
            .map(|(index, asset)| self.tile(index, asset, unit, project, &look, cx))
            .collect();
        let empty = tiles.is_empty().then(|| {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(crew(Pose::PecSit, 190., false))
                .child(title(words::NO_PARTS, 25.))
                .child(div().text_color(look.soft).child(words::NO_PARTS_TEXT))
        });
        let state = self.state.clone();
        let to_waits = move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| state.show(Screen::Play, cx));
        };
        let screen = Screen::Parts;
        let bar = bar(&self.state, screen, &controls, to_waits, &look, window, cx);
        let scrolled = self.scroll.offset().y < px(0.);
        let more = self.scroll.offset().y > -self.scroll.max_offset().y;
        let rights = self.rights(project, &look, cx);
        let parts = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("parts")
                    .size_full()
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .px(px(SIDE))
                    .pb(px(24.))
                    .flex()
                    .flex_col()
                    .child(self.head(&look, cx))
                    .children(empty)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x(px(GAP))
                            .gap_y(px(24.))
                            .children(tiles),
                    ),
            )
            .when(scrolled, |parts| parts.child(soft_edge(look.wall)))
            .when(more, |parts| parts.child(soft_foot(look.wall)));
        room(&look)
            .child(bar)
            .child(part(0, parts, cx))
            .children(rights.map(|(head, rights)| {
                part(
                    1,
                    div().child(enter(SharedString::from(head), 0, rights)),
                    cx,
                )
            }))
    }
}
