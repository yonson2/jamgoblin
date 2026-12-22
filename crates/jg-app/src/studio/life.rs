//! The small movements of the room: the candle, the steam, the dust in the sun, the arcade and the music.
//! Every movement repeats in 60 seconds, so there is no jump when the time starts again.

use std::f32::consts::{PI, TAU};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Div, Img, ParentElement as _, Styled as _, div, img, px};

use super::{RoomLayout, StudioView};

const MUG: (f32, f32) = (789., 533.);
/// The middle of the sunlight between the window and the floor: top and bottom.
const SUN: [(f32, f32); 2] = [(512., 185.), (490., 420.)];
const SPEAKERS: [(f32, f32); 2] = [(730., 246.), (979., 246.)];

impl StudioView {
    pub(super) fn life(&self, layout: &RoomLayout, dark: bool) -> Div {
        let seconds = if self.reduce_motion {
            0.
        } else {
            std::time::Duration::from_millis(self.clock.ms() % 60_000).as_secs_f32()
        };
        let scale = layout.scale;
        // A picture around a point of the room.
        let at = |image, x: f32, y: f32, size: f32, opacity: f32| -> Img {
            img(std::sync::Arc::clone(image))
                .absolute()
                .left(px(layout.left + (x - size / 2.) * scale))
                .top(px((y - size / 2.) * scale - layout.crop))
                .size(px(size * scale))
                .opacity(opacity)
        };
        let wave = |turns: f32| (seconds * TAU * turns / 60.).sin();
        let flicker = 0.05 * wave(41.) + 0.04 * wave(97.) + 0.03 * wave(173.);
        let glow = if dark { 0.75 } else { 0.32 };
        let candle = at(
            &self.store.candle,
            240. + wave(29.),
            529.,
            72. * (1. + flicker / 2.),
            glow + flicker,
        );
        let steam = (0..5_u8).map(|index| {
            let index = f32::from(index);
            let age = (seconds / 5. + index / 5.).fract();
            let sway = (age * 5. + index * 2. + seconds * TAU / 15.).sin() * 5. * age;
            let opacity = (age * PI).sin() * if dark { 0.16 } else { 0.34 };
            let (x, y) = MUG;
            at(
                &self.store.puff,
                x + sway,
                y - 34. * age,
                10. + 16. * age,
                opacity,
            )
        });
        let dust = (0..if dark { 0 } else { 12_u8 }).map(|index| {
            let index = f32::from(index);
            let age = (seconds / 20. + index * 0.618).fract();
            let depth = (index * 0.37).fract();
            let [(top_x, top), (bottom_x, bottom)] = SUN;
            let spread = 24. + 34. * depth;
            let x = top_x
                + (bottom_x - top_x) * depth
                + spread * (index * 2.4 + 0.5 * (seconds * TAU / 30. + index).sin()).sin();
            let y = top + (bottom - top) * depth + 26. * age;
            let opacity = (age * PI).sin() * 0.7;
            at(
                &self.store.puff,
                x,
                y,
                4. + (index * 0.71).fract() * 3.,
                opacity,
            )
        });
        div()
            .absolute()
            .size_full()
            .child(candle)
            .children(steam)
            .children(dust)
            .children(layout.testing.then(|| arcade(layout, seconds)))
            .children(layout.music.then(|| music(layout, seconds, dark)))
    }
}

/// Notes come out of the two speakers in turn.
fn music(layout: &RoomLayout, seconds: f32, dark: bool) -> Div {
    let color = gpui_kit::rgb(if dark { 0x00f2_c879 } else { 0x0095_1f52 });
    let notes = (0..4_u8).map(|index| {
        let (x, y) = SPEAKERS[usize::from(index % 2)];
        let index = f32::from(index);
        let age = (seconds / 4. + index / 4.).fract();
        let size = 11. + 4. * age;
        let sway = (age * TAU + index).sin() * 7.;
        div()
            .absolute()
            .left(px(layout.left + (x + sway - size / 2.) * layout.scale))
            .top(px((y - 46. * age - size) * layout.scale - layout.crop))
            .opacity((age * PI).sin() * 0.9)
            .text_color(color)
            .child(Icon::new(IconName::Music).size(px(size * layout.scale)))
    });
    div().absolute().size_full().children(notes)
}

/// Project the paddles and ball onto the tilted cabinet display.
fn arcade(layout: &RoomLayout, seconds: f32) -> Div {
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
