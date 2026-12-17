//! Every media file: an image grid and a sound list, each with its usage-rights badge.
//! The bytes arrive through `ReadBlob`. Sounds play through `audio.rs`.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, Render, RenderImage, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Task, TestSupportExt as _, Window, div, img, px, relative,
};
use jg_protocol::jg_domain::asset::AssetEntry;
use jg_protocol::jg_domain::common::RelPath;

use crate::audio::{Audio, AudioStatus, Playback, TICK};
use crate::ids;
use crate::models::AppState;
use crate::models::project::{MediaKind, badge_word, media_kind};
use crate::studio::sprites::decode_png;
use crate::words;

const TILE: f32 = 180.;
const PLAY_WIDTH: f32 = 72.;

enum Thumb {
    Loading,
    Ready(Arc<RenderImage>),
    Failed,
}

pub struct AssetsView {
    state: Entity<AppState>,
    audio: Audio,
    thumbs: HashMap<RelPath, Thumb>,
    /// Why a sound did not play.
    notice: Option<(RelPath, &'static str)>,
    playback: Option<Playback>,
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
            notice: None,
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

    fn tile(&self, asset: &AssetEntry, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let picture = match self.thumbs.get(&asset.media) {
            Some(Thumb::Ready(image)) => img(image.clone())
                .size_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            _ => div().size_full().bg(theme.muted).into_any_element(),
        };
        let badge = badge_word(asset.badge);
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
                    .rounded_md()
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme.border)
                    .child(picture),
            )
            .child(div().text_sm().truncate().child(asset.media.to_string()))
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(badge),
            )
            .into_any_element()
    }

    fn sound(&self, asset: &AssetEntry, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let path = asset.media.clone();
        let playing = self.playback.as_ref().filter(|now| now.path == path);
        let label = match playing {
            Some(now) if !now.paused => words::PAUSE,
            _ => words::PLAY,
        };
        let badge = badge_word(asset.badge);
        let mut row = div()
            .id(SharedString::from(ids::asset(&path)))
            .role(Role::Group)
            .test_support()
            .aria_label(format!("{path}: {badge}"))
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div().w(px(PLAY_WIDTH)).flex_none().child(
                            Button::new(SharedString::from(ids::play(&path)))
                                .primary()
                                .w_full()
                                .label(label)
                                .on_click(cx.listener({
                                    let path = path.clone();
                                    move |view, _, _, cx| view.toggle(path.clone(), cx)
                                })),
                        ),
                    )
                    .child(div().flex_1().truncate().child(path.to_string()))
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(badge),
                    ),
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

/// `m:ss.d`: short sounds need the tenths.
fn clock(time: std::time::Duration) -> String {
    let tenths = time.as_millis() / 100;
    let seconds = tenths / 10;
    format!("{}:{:02}.{}", seconds / 60, seconds % 60, tenths % 10)
}

impl Render for AssetsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let assets: Vec<AssetEntry> = self
            .state
            .read(cx)
            .project
            .as_ref()
            .map_or_else(Vec::new, |project| project.read(cx).snapshot.assets.clone());
        let (mut tiles, mut sounds) = (Vec::new(), Vec::new());
        for asset in &assets {
            match media_kind(asset.media.as_str()) {
                Some(MediaKind::Image) => {
                    self.load_thumb(&asset.media, cx);
                    tiles.push(self.tile(asset, cx));
                }
                Some(MediaKind::Sound) => sounds.push(self.sound(asset, cx)),
                None => {}
            }
        }
        let mut page = div()
            .id("assets")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_6()
            .child(div().text_xl().child(words::ASSETS));
        if tiles.is_empty() && sounds.is_empty() {
            return page.child(words::NO_ASSETS);
        }
        if !tiles.is_empty() {
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(words::IMAGES))
                    .child(div().flex().flex_wrap().gap_4().children(tiles)),
            );
        }
        if !sounds.is_empty() {
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(words::SOUNDS))
                    .children(sounds),
            );
        }
        page
    }
}
