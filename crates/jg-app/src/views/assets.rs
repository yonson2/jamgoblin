//! Every media file: an image grid and a sound list, each with its usage-rights badge.
//! The bytes arrive through `ReadBlob`. Sounds play through `audio.rs`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, theme::Theme};
use gpui_kit::{
    AnyElement, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, Render, RenderImage, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Task, TestSupportExt as _, Window, div, img,
    prelude::FluentBuilder as _, px, relative,
};
use jg_protocol::jg_domain::asset::AssetEntry;
use jg_protocol::jg_domain::common::RelPath;

use crate::audio::{Audio, AudioStatus, Playback, TICK};
use crate::ids;
use crate::models::AppState;
use crate::models::project::{MediaKind, ProjectModel, media_kind};
use crate::studio::sprites::decode_png;
use crate::views::Screen;
use crate::views::parts::{
    CONTENT_WIDTH, Tone, asset_badge, banner, counted_title, empty_state, file_name, folder,
    open_button, page, pill,
};
use crate::words;

const TILE: f32 = 168.;
const PLAY_WIDTH: f32 = 96.;

enum Thumb {
    Loading,
    Ready(Arc<RenderImage>),
    Failed,
}

pub struct AssetsView {
    state: Entity<AppState>,
    audio: Audio,
    thumbs: HashMap<RelPath, Thumb>,
    saving_artwork: bool,
    artwork_error: Option<(RelPath, String)>,
    /// Why a sound did not play.
    notice: Option<(RelPath, &'static str)>,
    playback: Option<Playback>,
    /// Files that Needs you lists as checks to fix.
    to_fix: Vec<RelPath>,
    _ticker: Option<Task<()>>,
}

impl AssetsView {
    pub fn new(state: Entity<AppState>, audio: Audio, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        // Progress, 10 times per second, while the audio thread runs.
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
        Self {
            state,
            audio,
            thumbs: HashMap::new(),
            saving_artwork: false,
            artwork_error: None,
            notice: None,
            to_fix: Vec::new(),
            playback: None,
            _ticker: ticker,
        }
    }

    /// Frees the decoded images. The root calls it when the screen closes.
    pub fn release(&mut self, window: &mut Window) {
        for (_, thumb) in self.thumbs.drain() {
            if let Thumb::Ready(image) = thumb {
                let _ = window.drop_image(image);
            }
        }
    }

    fn load_thumb(&mut self, path: &RelPath, cx: &mut Context<Self>) {
        if self.thumbs.contains_key(path) {
            return;
        }
        let state = self.state.read(cx);
        let (Some(project), source) = (state.project.as_ref(), state.source.clone()) else {
            return;
        };
        let id = project.read(cx).id.clone();
        self.thumbs.insert(path.clone(), Thumb::Loading);
        let path = path.clone();
        cx.spawn(async move |this, cx| {
            let bytes = source.read_blob(&id, &path).await;
            let image = match bytes {
                Ok(bytes) => {
                    cx.background_executor()
                        .spawn(async move { decode_png(&bytes) })
                        .await
                }
                Err(_) => None,
            };
            let _ = this.update(cx, |view, cx| {
                view.thumbs
                    .insert(path, image.map_or(Thumb::Failed, Thumb::Ready));
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle(&mut self, path: RelPath, cx: &mut Context<Self>) {
        self.notice = None;
        match &self.playback {
            Some(playing) if playing.path == path && !playing.paused => return self.audio.pause(),
            Some(playing) if playing.path == path => return self.audio.resume(),
            _ => {}
        }
        if self.audio.status() == AudioStatus::NoDevice {
            self.notice = Some((path, words::NO_AUDIO_DEVICE));
            cx.notify();
            return;
        }
        let state = self.state.read(cx);
        let (Some(project), source) = (state.project.as_ref(), state.source.clone()) else {
            return;
        };
        let id = project.read(cx).id.clone();
        cx.spawn(async move |this, cx| {
            let bytes = source.read_blob(&id, &path).await;
            let _ = this.update(cx, |view, cx| {
                if let Ok(bytes) = bytes {
                    view.audio.play(path, bytes);
                } else {
                    view.notice = Some((path, words::CANNOT_PLAY));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn badge(&self, asset: &AssetEntry) -> (&'static str, Tone) {
        asset_badge(asset, self.to_fix.contains(&asset.media))
    }

    fn set_artwork(&mut self, path: RelPath, clear: bool, cx: &mut Context<Self>) {
        self.artwork_error = None;
        self.saving_artwork = true;
        cx.notify();
        let save = self.state.update(cx, |state, cx| {
            state.set_artwork((!clear).then(|| path.clone()), cx)
        });
        cx.spawn(async move |this, cx| {
            let result = save.await;
            let _ = this.update(cx, |view, cx| {
                view.saving_artwork = false;
                view.artwork_error = result.err().map(|message| (path, message));
                cx.notify();
            });
        })
        .detach();
    }

    fn tile(&self, asset: &AssetEntry, easel: Option<bool>, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let picture = match self.thumbs.get(&asset.media) {
            Some(Thumb::Ready(image)) => img(image.clone())
                .size_full()
                .rounded_lg()
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            _ => div().size_full().bg(theme.muted).into_any_element(),
        };
        let (badge, tone) = self.badge(asset);
        div()
            .id(SharedString::from(ids::asset(&asset.media)))
            .role(Role::Group)
            .test_support()
            .aria_label(format!("{}: {badge}", asset.media))
            .w(px(TILE))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .size(px(TILE))
                    .rounded_lg()
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme.border)
                    .when(easel == Some(true), |tile| {
                        tile.border_2().border_color(theme.primary)
                    })
                    .child(picture),
            )
            .child(
                div()
                    .mt_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(file_name(&asset.media)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .truncate()
                    .child(folder(&asset.media)),
            )
            .child(div().mt_1().flex().child(pill(badge, tone, theme)))
            .children(easel.map(|selected| {
                let path = asset.media.clone();
                let label = if selected {
                    words::CLEAR_EASEL
                } else {
                    words::SHOW_ON_EASEL
                };
                Button::new(SharedString::from(ids::easel(&path)))
                    .mt_1()
                    .w_full()
                    .icon(if selected {
                        IconName::Check
                    } else {
                        IconName::Image
                    })
                    .label(label)
                    .accessibility_label(format!("{label}, {path}"))
                    .when(selected, Button::primary)
                    .disabled(self.saving_artwork)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.set_artwork(path.clone(), selected, cx);
                    }))
            }))
            .children(self.artwork_error.as_ref().and_then(|(path, message)| {
                if path != &asset.media {
                    return None;
                }
                let error = format!("{} {message}", words::EASEL_FAILED);
                Some(
                    div()
                        .id("easel-error")
                        .role(Role::Alert)
                        .test_support()
                        .aria_label(error.clone())
                        .text_sm()
                        .text_color(theme.danger)
                        .child(error),
                )
            }))
            .into_any_element()
    }

    fn sound(&self, asset: &AssetEntry, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let path = asset.media.clone();
        let playing = self.playback.as_ref().filter(|now| now.path == path);
        let (label, icon) = match playing {
            Some(now) if !now.paused => (words::PAUSE, IconName::Pause),
            _ => (words::PLAY, IconName::Play),
        };
        let (badge, tone) = self.badge(asset);
        let mut row = div()
            .id(SharedString::from(ids::asset(&path)))
            .role(Role::Group)
            .test_support()
            .aria_label(format!("{path}: {badge}"))
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .py_3()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div().w(px(PLAY_WIDTH)).flex_none().child(
                            Button::new(SharedString::from(ids::play(&path)))
                                .w_full()
                                .icon(icon)
                                .label(label)
                                .on_click(cx.listener({
                                    let path = path.clone();
                                    move |view, _, _, cx| view.toggle(path.clone(), cx)
                                })),
                        ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_w_0()
                            .flex()
                            .items_baseline()
                            .gap_2()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(file_name(&path)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(folder(&path)),
                            ),
                    )
                    .child(pill(badge, tone, &theme)),
            );
        let status = match (&self.notice, playing) {
            (Some((notice, text)), _) if *notice == path => Some((*text).to_owned()),
            (_, Some(now)) => {
                let fraction = now.total.map_or(0., |total| {
                    (now.position.as_secs_f32() / total.as_secs_f32().max(0.001)).min(1.)
                });
                row = row.child(
                    div().h(px(4.)).w_full().rounded_md().bg(theme.muted).child(
                        div()
                            .h_full()
                            .w(relative(fraction))
                            .rounded_md()
                            .bg(theme.primary),
                    ),
                );
                Some(match now.total {
                    Some(total) => format!("{} / {}", clock(now.position), clock(total)),
                    None => clock(now.position),
                })
            }
            _ => None,
        };
        if let Some(status) = status {
            row = row.child(
                div()
                    .id(SharedString::from(ids::sound_status(&path)))
                    .role(Role::Status)
                    .test_support()
                    .aria_label(status.clone())
                    .text_sm()
                    .child(status),
            );
        }
        row.into_any_element()
    }
}

/// "Images 3" in small grey text, over one block of a group.
fn sub_label(word: &str, count: usize, theme: &Theme) -> Div {
    div()
        .mt_1()
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(format!("{word} {count}"))
}

/// `m:ss.d`: short sounds need the tenths.
fn clock(time: std::time::Duration) -> String {
    let tenths = time.as_millis() / 100;
    let seconds = tenths / 10;
    format!("{}:{:02}.{}", seconds / 60, seconds % 60, tenths % 10)
}

impl Render for AssetsView {
    #[allow(clippy::too_many_lines, reason = "one element tree")]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (assets, to_fix, effects) = self.state.read(cx).project.as_ref().map_or_else(
            || (Vec::new(), Vec::new(), Vec::new()),
            |project| {
                let project = project.read(cx);
                let snapshot = &project.snapshot;
                let to_fix = snapshot.checks.iter().map(|check| check.file.clone());
                // What is wrong with each file, so one file to fix can be named in the banner.
                let effects = snapshot
                    .checks
                    .iter()
                    .map(|check| (check.file.clone(), project.check_words(check).1));
                (snapshot.assets.clone(), to_fix.collect(), effects.collect())
            },
        );
        self.to_fix = to_fix;
        let project = self
            .state
            .read(cx)
            .project
            .as_ref()
            .map(|model| model.read(cx));
        let choices: HashSet<_> = project
            .into_iter()
            .flat_map(ProjectModel::artwork_choices)
            .cloned()
            .collect();
        let selected = project
            .and_then(ProjectModel::studio_artwork)
            .map(|(path, _)| path);
        let mut groups: [(&str, Vec<AnyElement>, Vec<AnyElement>); 2] = [
            (words::IN_THE_GAME, Vec::new(), Vec::new()),
            (words::SOURCE_FILES, Vec::new(), Vec::new()),
        ];
        for asset in &assets {
            let group = &mut groups[usize::from(!asset.media.is_in("game"))];
            match media_kind(asset.media.as_str()) {
                Some(MediaKind::Image) => {
                    self.load_thumb(&asset.media, cx);
                    let easel = choices
                        .contains(&asset.media)
                        .then_some(selected.as_ref() == Some(&asset.media));
                    group.1.push(self.tile(asset, easel, cx));
                }
                Some(MediaKind::Sound) => group.2.push(self.sound(asset, cx)),
                None => {}
            }
        }
        let theme = cx.theme().clone();
        let mut page = page("assets", words::ASSETS);
        if groups
            .iter()
            .all(|(_, tiles, sounds)| tiles.is_empty() && sounds.is_empty())
        {
            return page.child(empty_state(
                "assets-empty",
                words::NO_ASSETS,
                words::NO_ASSETS_TEXT,
                IconName::Image,
                Some(open_button(
                    "assets-open-chat",
                    words::OPEN_CHAT,
                    Screen::Chat,
                    &self.state,
                )),
                &theme,
            ));
        }
        let summary = self.state.read(cx).project.as_ref().and_then(|project| {
            let project = project.read(cx);
            let summary = project.rights_summary();
            (project.game_files().next().is_some() && summary != words::READY_TO_SELL)
                .then_some(summary)
        });
        if let Some(summary) = summary {
            page = page.child(
                banner(
                    Tone::Danger,
                    IconName::Lock,
                    summary,
                    Some(words::BLOCKED_TEXT.to_owned()),
                    &theme,
                )
                .max_w(px(CONTENT_WIDTH))
                .child(open_button(
                    "assets-open-rights",
                    words::OPEN_USAGE_RIGHTS,
                    Screen::Rights,
                    &self.state,
                )),
            );
        }
        let fix: Vec<&AssetEntry> = assets
            .iter()
            .filter(|asset| self.to_fix.contains(&asset.media))
            .collect();
        if !fix.is_empty() {
            let (title, body) = match fix.as_slice() {
                [one] => (
                    format!("{}: {}", file_name(&one.media), words::FILE_TO_FIX),
                    effects
                        .iter()
                        .find(|(file, _)| *file == one.media)
                        .map_or(words::FIX_TEXT, |(_, effect)| *effect)
                        .to_owned(),
                ),
                _ => (
                    format!("{} {} {}", fix.len(), words::KIND_FILE[1], words::TO_FIX),
                    words::FIX_TEXT.to_owned(),
                ),
            };
            page = page.child(
                banner(
                    Tone::Warning,
                    IconName::TriangleAlert,
                    title,
                    Some(body),
                    &theme,
                )
                .max_w(px(CONTENT_WIDTH))
                .child(open_button(
                    "assets-open-needs-you",
                    words::OPEN_NEEDS_YOU,
                    Screen::NeedsYou,
                    &self.state,
                )),
            );
        }
        for (index, (title, tiles, sounds)) in groups.into_iter().enumerate() {
            let count = tiles.len() + sounds.len();
            if count == 0 && index == 0 {
                page = page.child(
                    div()
                        .max_w(px(CONTENT_WIDTH))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(counted_title(title, 0, &theme))
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child(words::NO_GAME_FILES_YET),
                        ),
                );
                continue;
            }
            if count == 0 {
                continue;
            }
            page = page.child(
                div()
                    .max_w(px(CONTENT_WIDTH))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(counted_title(title, count, &theme))
                    .when(!tiles.is_empty(), |group| {
                        group
                            .child(sub_label(words::IMAGES, tiles.len(), &theme))
                            .child(div().flex().flex_wrap().gap_4().children(tiles))
                    })
                    .when(!sounds.is_empty(), |group| {
                        group
                            .child(sub_label(words::SOUNDS, sounds.len(), &theme))
                            .child(div().flex().flex_col().gap_2().children(sounds))
                    }),
            );
        }
        page
    }
}
