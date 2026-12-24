//! Stop and point: the game stands still, the director points at a thing, and says what they want
//! there.

use std::io::Cursor;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, RenderImage, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, px,
};
use image::imageops::{crop_imm, thumbnail};
use image::{Frame, ImageFormat, Rgb, RgbImage, RgbaImage};
use jg_protocol::NewNote;
use jg_protocol::jg_domain::note::Point;

use crate::ids;
use crate::models::AppState;
use crate::models::stage::{Pointing, StageModel};
use crate::theme::Look;
use crate::views::kit::{Ink, InkButton, Voice, card, ring_drawing, tag, title};
use crate::words;

/// The most names beside the game.
const NAMES: usize = 8;
/// The ring around a small thing, or around a place with no thing.
const RING: f32 = 72.;
const TAG: f32 = 32.;
/// The picture of a note in the chat, for a screen with two pixels in each point.
const STRIP: (u32, u32) = (472, 184);
const MARK: f32 = 22.;

/// The card where the director writes the note.
pub struct PointView {
    state: Entity<AppState>,
    model: Entity<StageModel>,
    words: Entity<TextareaState>,
    open: bool,
}

impl PointView {
    pub fn new(
        state: Entity<AppState>,
        model: Entity<StageModel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        cx.observe_in(&model, window, |view, model, window, cx| {
            let pointing = model.read(cx).pointing();
            let open = pointing.is_some_and(|pointing| pointing.at.is_some());
            if open && !view.open {
                view.words.update(cx, |words, cx| words.focus(window, cx));
            }
            if open != view.open {
                view.open = open;
                cx.notify();
            }
        })
        .detach();
        let words = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 5)
                .submit_on_enter(true)
                .placeholder(words::WHAT_HERE)
        });
        cx.subscribe_in(&words, window, |view, _, event, window, cx| match event {
            InputEvent::PressEnter { shift: false, .. } => view.send(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        })
        .detach();
        Self {
            state,
            model,
            words,
            open: false,
        }
    }

    pub fn cancel(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.model.update(cx, StageModel::stop_pointing);
        self.words
            .update(cx, |words, cx| words.set_value("", window, cx));
        window.blur(cx);
    }

    fn send(&self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.words.read(cx).value().trim().to_owned();
        if text.is_empty() || !self.state.read(cx).can_send() {
            return;
        }
        let Some(shot) = self.model.read(cx).shot() else {
            return;
        };
        self.cancel(window, cx);
        let state = self.state.clone();
        let picture = shot.picture;
        let png = cx.background_spawn(async move { png(&picture) });
        let take = serde_json::to_string(&shot.take).unwrap_or_default();
        cx.spawn(async move |_, cx| {
            let Some(picture) = png.await else { return };
            let note = Box::new(NewNote {
                point: shot.point,
                picture,
                take,
            });
            state.update(cx, |state, cx| state.send_note(text, Some(note), cx));
        })
        .detach();
    }
}

impl Render for PointView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div();
        }
        let look = Look::of(cx);
        let connected = self.state.read(cx).can_send();
        let ready = connected && !self.words.read(cx).value().trim().is_empty();
        card(&look)
            .w_full()
            .max_w(px(320.))
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div().id(ids::NOTE_INPUT).test_support().child(
                    Textarea::new(&self.words)
                        .appearance(false)
                        .accessibility_id(ids::NOTE_INPUT)
                        .aria_label(words::WHAT_HERE),
                ),
            )
            .when(!connected, |card| {
                card.child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(17.))
                        .text_color(look.soft)
                        .child(words::NEEDS_AGENTS),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap_reverse()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        InkButton::new(ids::NOTE_CANCEL, words::CANCEL)
                            .quiet()
                            .on_click(cx.listener(|view, _, window, cx| view.cancel(window, cx))),
                    )
                    .child(
                        InkButton::new(ids::NOTE_SEND, words::SEND_TO_PEC)
                            .icon(Ink::Send)
                            .jam()
                            .disabled(!ready)
                            .on_click(cx.listener(|view, _, window, cx| view.send(window, cx))),
                    ),
            )
    }
}

/// What the director can point at, beside the game.
pub fn names(model: &Entity<StageModel>, look: &Look, cx: &gpui_kit::App) -> Div {
    let stage = model.read(cx);
    let here = stage
        .pointing()
        .and_then(|pointing| pointing.thing.as_ref());
    let mut names: Vec<_> = stage.things().iter().map(|t| t.name.clone()).collect();
    names.truncate(NAMES);
    let focus = look.jam_text;
    let (line, jam, panel) = (look.line, look.jam, look.panel);
    let chips = names.into_iter().enumerate().map(|(index, name)| {
        let on = here.is_some_and(|thing| thing.name == name);
        let model = model.clone();
        let label = SharedString::from(name.clone());
        gpui_kit::base::Button::new(SharedString::from(ids::thing(index)))
            .accessibility_label(label.clone())
            .max_w_full()
            .h(px(36.))
            .px(px(13.))
            .border(px(2.5))
            .border_color(line)
            .rounded(px(12.))
            .bg(if on { jam } else { panel })
            .text_color(if on {
                gpui_kit::white().into()
            } else {
                look.text
            })
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .focus_visible(move |style| style.border_color(focus))
            .child(div().min_w_0().truncate().child(label))
            .on_click(move |_, _, cx| {
                model.update(cx, |model, cx| model.point_at_name(&name, cx));
            })
    });
    div()
        .w_full()
        .max_w(px(250.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(title(words::POINT_AT, 21.))
        .child(div().text_color(look.soft).child(words::POINT_AT_TEXT))
        .child(div().flex().flex_wrap().gap(px(8.)).children(chips))
}

/// The ring and the name on the thing. `size` is the picture in pixels, `shown` its width on the
/// screen.
pub fn mark(
    pointing: &Pointing,
    size: (u32, u32),
    shown: f32,
    look: &Look,
) -> Option<impl IntoElement + use<>> {
    let (x, y) = pointing.at?;
    #[expect(clippy::cast_precision_loss, reason = "a place on the screen")]
    let (points, middle, sides) = {
        let points = shown / size.0 as f32;
        // A thing that fills the picture, for example the sky, has no edge to draw around.
        let thing = pointing.thing.as_ref().filter(|thing| {
            thing.width as f32 * points < shown * 0.7 && thing.height as f32 * points < shown
        });
        match thing {
            Some(thing) => (
                points,
                (
                    thing.x as f32 + thing.width as f32 / 2.,
                    thing.y as f32 + thing.height as f32 / 2.,
                ),
                (thing.width as f32 * points, thing.height as f32 * points),
            ),
            None => (points, (x as f32, y as f32), (0., 0.)),
        }
    };
    let grown = |side: f32| (side * 1.25 + 32.).max(RING).round();
    let (width, height) = (grown(sides.0), grown(sides.1));
    let (left, top) = (middle.0 * points, middle.1 * points);
    let above = top - height / 2. - TAG - 8.;
    let tag_top = if above > 8. {
        above
    } else {
        top + height / 2. + 8.
    };
    let name = pointing.thing.as_ref();
    let name = name.map_or(words::HERE.to_owned(), |thing| thing.name.clone());
    Some(
        div()
            .id(ids::POINT_MARK)
            .role(Role::Note)
            .test_support()
            .aria_label(name.clone())
            .absolute()
            .size_full()
            .child(
                ring_drawing(width, height, look)
                    .absolute()
                    .left(px(left - width / 2.))
                    .top(px(top - height / 2.)),
            )
            .child(
                // The name stands over the middle of the thing, however long it is.
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(tag_top))
                    .w(px(0.))
                    .flex()
                    .justify_center()
                    .child(tag(name, Voice::Director, None, look)),
            ),
    )
}

fn png(picture: &RenderImage) -> Option<Vec<u8>> {
    let size = picture.size(0);
    let pixels = picture.as_bytes(0)?.as_chunks::<4>().0.iter();
    let rgb: Vec<u8> = pixels
        .flat_map(|bgra| [bgra[2], bgra[1], bgra[0]])
        .collect();
    let (width, height) = (size.width.0.cast_unsigned(), size.height.0.cast_unsigned());
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::from_raw(width, height, rgb)?
        .write_to(&mut bytes, ImageFormat::Png)
        .ok()?;
    Some(bytes.into_inner())
}

/// The picture of a note for the chat: the part around the place, with a mark on it.
pub fn strip(png: &[u8], point: &Point) -> Option<Arc<RenderImage>> {
    let picture = image::load_from_memory_with_format(png, ImageFormat::Png)
        .ok()?
        .into_rgb8();
    let (width, height) = picture.dimensions();
    let tall = (width * STRIP.1 / STRIP.0).min(height);
    let top = point.y.saturating_sub(tall / 2).min(height - tall);
    let mut small = thumbnail(
        &crop_imm(&picture, 0, top, width, tall).to_image(),
        STRIP.0,
        STRIP.1,
    );
    #[expect(clippy::cast_precision_loss, reason = "a small picture")]
    {
        let scale = STRIP.0 as f32 / width as f32;
        let (x, y) = (
            point.x as f32 * scale,
            point.y.saturating_sub(top) as f32 * scale,
        );
        for (at_x, at_y, pixel) in small.enumerate_pixels_mut() {
            let far = (at_x as f32 - x).hypot(at_y as f32 - y) - MARK;
            if far.abs() < 3. {
                *pixel = Rgb([0xd2, 0x15, 0x60]);
            } else if far.abs() < 6. {
                *pixel = Rgb([0xff, 0xf6, 0xec]);
            }
        }
    }
    let bgra: Vec<u8> = small
        .pixels()
        .flat_map(|Rgb([r, g, b])| [*b, *g, *r, 255])
        .collect();
    let frame = Frame::new(RgbaImage::from_raw(STRIP.0, STRIP.1, bgra)?);
    Some(Arc::new(RenderImage::new(vec![frame])))
}
