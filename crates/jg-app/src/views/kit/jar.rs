//! Jars: a small one for each version, a big one for each game.

use std::sync::Arc;

use gpui_kit::{
    Corners, Div, Image, ImageFormat, ImageSource, Img, ParentElement as _, Rgba, SharedString,
    Styled as _, div, px, rgb,
};

use super::{drawing, framed, hex, title};
use crate::theme::{CREAM, INK, Look};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    /// It comes later.
    Empty,
    /// A goblin makes it. 0 to 1.
    Part(f32),
    Full,
}

/// The lid is mint for the version in play.
pub fn version_jar(fill: Fill, number: Option<u32>, in_play: bool, width: f32, look: &Look) -> Div {
    const GLASS: &str = "M8 22c0-3 2-4 4-6h28c2 2 4 3 4 6v32c0 5-3 8-8 8H16c-5 0-8-3-8-8z";
    let jam = match fill {
        Fill::Empty => None,
        // Steps, so a slow change does not make a new drawing for each frame.
        Fill::Part(part) => Some((part.clamp(0., 1.) * 20.).round() / 20.),
        Fill::Full => Some(1.),
    };
    let line = hex(if jam.is_some() { look.line } else { look.dash });
    let inside = jam.map_or_else(
        || {
            format!(
                r#"<path d="{GLASS}" fill="{}" fill-opacity="{:.2}"/>"#,
                hex(look.glass),
                look.glass.a
            )
        },
        |jam| {
            let y = 58. - 40. * jam;
            format!(
                r##"<clipPath id="g"><path d="{GLASS}"/></clipPath><g clip-path="url(#g)"><rect width="52" height="66" fill="{cream}"/><path d="M0 {y}q6.5-4 13 0t13 0 13 0 13 0V66H0z" fill="{jam}"/><path d="M0 {y}q6.5-4 13 0t13 0 13 0 13 0" stroke="#ff799a" stroke-width="2.5" fill="none"/></g>"##,
                cream = hex(CREAM),
                jam = hex(look.jam),
            )
        },
    );
    let dashes = if jam.is_some() {
        ""
    } else {
        r#" stroke-dasharray="5 4""#
    };
    let shine = if jam.is_some() {
        r##"<path d="M14 26v14" stroke="#fff" stroke-width="3.5" stroke-linecap="round" opacity=".85"/>"##
    } else {
        ""
    };
    let lid = hex(if in_play { look.mint } else { look.twine });
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 52 66">{inside}<path d="{GLASS}" fill="none" stroke="{line}" stroke-width="2.8"{dashes}/><rect x="9" y="5" width="34" height="11" rx="4" fill="{lid}" stroke="{line}" stroke-width="2.8"/>{shine}</svg>"#,
        w = width,
        h = width * 66. / 52.,
    );
    let unit = width / 52.;
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(66. * unit))
        .child(drawing(&source, width, 66. * unit))
        .children(number.map(|number| {
            title(number.to_string(), 14. * unit)
                .absolute()
                .left(px(16. * unit))
                .top(px(32. * unit))
                .w(px(24. * unit))
                .h(px(21. * unit))
                .flex()
                .items_center()
                .justify_center()
                .border(px(2. * unit))
                .border_color(INK)
                .rounded(px(5. * unit))
                .bg(CREAM)
                .text_color(INK)
        }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    Check,
    Dots,
    Stripe,
}

/// The cloth on the lid of a game's jar: each game has its own.
#[derive(Clone, Copy, Debug)]
pub struct Cloth {
    pub pattern: Pattern,
    pub colour: Rgba,
    pub second: Rgba,
}

/// For a game with no colours of its own.
const PALETTES: [[u32; 4]; 5] = [
    [0x0021_2f6b, 0x0035_7a5a, 0x006f_ae1d, 0x00ff_e08a],
    [0x000e_4a5c, 0x001f_8a8c, 0x00f2_743b, 0x00ff_e3c2],
    [0x001d_1b4c, 0x004a_37b0, 0x00ff_8a5c, 0x00ff_d9c9],
    [0x0059_1a3a, 0x00b3_2d5c, 0x00f0_a45c, 0x00ff_edc9],
    [0x0023_3b2a, 0x004e_7a3a, 0x00d9_b13b, 0x00f7_f0cf],
];

/// How the jar of a game looks: its cloth, and the place in it until there is a picture.
pub fn game_look(name: &str, colours: &[String]) -> (Cloth, ImageSource) {
    let seed = name.bytes().fold(7_usize, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(usize::from(byte))
    });
    let mut world: Vec<Rgba> = colours
        .iter()
        .filter_map(|colour| Rgba::try_from(colour.as_str()).ok())
        .collect();
    if world.len() < 2 {
        world = PALETTES[seed % PALETTES.len()].map(rgb).to_vec();
    }
    let light = |colour: &Rgba| colour.r * 0.3 + colour.g * 0.6 + colour.b * 0.1;
    world.sort_by(|a, b| light(a).total_cmp(&light(b)));
    let (dark, bright) = (world[0], world[world.len() - 1]);
    let (hill, strong) = (world[1], world[world.len() / 2]);
    let pattern = [Pattern::Check, Pattern::Dots, Pattern::Stripe][seed % 3];
    let cloth = Cloth {
        pattern,
        colour: strong,
        second: rgb(0x00ff_fdf8),
    };
    let place = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="390" height="844" viewBox="0 0 390 844"><rect width="390" height="844" fill="{dark}"/><circle cx="285" cy="300" r="62" fill="{bright}"/><g fill="{bright}" opacity=".7"><circle cx="70" cy="210" r="6"/><circle cx="150" cy="330" r="4"/><circle cx="205" cy="190" r="5"/><circle cx="60" cy="410" r="4"/></g><path d="M0 560q110-120 220-30t170-40v354H0z" fill="{hill}"/><path d="M0 650q90-70 190-20t200-30v244H0z" fill="{strong}"/></svg>"#,
        dark = hex(dark),
        bright = hex(bright),
        hill = hex(hill),
        strong = hex(strong),
    );
    let place = Image::from_bytes(ImageFormat::Svg, place.into_bytes());
    (cloth, Arc::new(place).into())
}

const JAR: &str =
    "M22 92c0-9 6-13 13-19h170c7 6 13 10 13 19v176c0 16-10 26-26 26H48c-16 0-26-10-26-26z";
const CLOTH: &str = "M46 60C30 74 16 84 10 100c10 6 16-4 26 0s14 9 26 5 16-10 28-6 18 9 30 6 18-9 30-6 16 10 28 6 16-9 26-5 16 6 26 0c-6-16-20-26-36-40z";

/// The game is in the glass. With no cloth the jar is empty: the place of a new game.
pub fn game_jar(cloth: Option<Cloth>, inside: Option<ImageSource>, width: f32, look: &Look) -> Div {
    let unit = width / 240.;
    let height = 304. * unit;
    let front = cloth.map_or_else(|| empty(width, look), |cloth| closed(cloth, width));
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .children(inside.map(|inside| {
            div()
                .absolute()
                .left(px(23. * unit))
                .top(px(76. * unit))
                .w(px(194. * unit))
                .h(px(216. * unit))
                .child(framed(inside, Corners::all(px(26. * unit))))
        }))
        .child(front.absolute().left_0().top_0())
}

fn closed(cloth: Cloth, width: f32) -> Img {
    let (one, two) = (hex(cloth.colour), hex(cloth.second));
    let pattern = match cloth.pattern {
        Pattern::Check => format!(
            r#"<rect width="22" height="22" fill="{two}"/><rect width="11" height="22" fill="{one}" opacity=".55"/><rect width="22" height="11" fill="{one}" opacity=".55"/>"#
        ),
        Pattern::Dots => format!(
            r#"<rect width="22" height="22" fill="{one}"/><circle cx="6" cy="6" r="3.4" fill="{two}"/><circle cx="17" cy="17" r="3.4" fill="{two}"/>"#
        ),
        Pattern::Stripe => format!(
            r#"<rect width="22" height="304" fill="{one}"/><rect width="10" height="304" fill="{two}"/>"#
        ),
    };
    // A stripe has no seams: its tile is as high as the jar.
    let tile = if cloth.pattern == Pattern::Stripe {
        304
    } else {
        22
    };
    let (ink, height) = (hex(INK), width * 304. / 240.);
    let source = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 240 304" stroke-linejoin="round" stroke-linecap="round"><defs><pattern id="p" width="22" height="{tile}" patternUnits="userSpaceOnUse">{pattern}</pattern></defs><path d="{JAR}" fill="none" stroke="{ink}" stroke-width="5"/><path d="M38 116v96M38 232v8" stroke="#fff" stroke-width="9" opacity=".8"/><path d="M50 58c-4-22 24-40 70-40s74 18 70 40z" fill="url(#p)" stroke="{ink}" stroke-width="5"/><path d="{CLOTH}" fill="url(#p)" stroke="{ink}" stroke-width="5"/><path d="M44 100l8-24M88 98l4-22M150 98l-4-22M196 100l-8-24" stroke="{ink}" stroke-width="3" opacity=".55"/><g fill="#e9a25a" stroke="{ink}" stroke-width="4"><rect x="43" y="54" width="154" height="13" rx="6.5"/><path d="M120 60c-10-14-26-13-26-3s16 10 26 3c10-14 26-13 26-3s-16 10-26 3zM118 62l-10 22M122 62l12 20"/></g></svg>"##
    );
    drawing(&source, width, height)
}

fn empty(width: f32, look: &Look) -> Img {
    let height = width * 304. / 240.;
    let source = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 240 304" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="{JAR}" fill="{glass}" fill-opacity="{alpha:.2}"/><g stroke="{dash}" stroke-width="5" stroke-dasharray="13 10"><path d="{JAR}"/><rect x="50" y="52" width="140" height="20" rx="9"/></g><path d="M38 116v70M38 206v8" stroke="#fff" stroke-width="9" opacity=".8"/><path d="M120 150v64M88 182h64" stroke="{plus}" stroke-width="13"/></svg>"##,
        glass = hex(look.glass),
        alpha = look.glass.a,
        dash = hex(look.dash),
        plus = hex(look.jam_text),
    );
    drawing(&source, width, height)
}

/// The paper label on a game's jar.
pub fn game_name(name: impl Into<SharedString>, size: f32) -> Div {
    title(name, size)
        .flex()
        .justify_center()
        .text_center()
        .px(px(6.))
        .py(px(11.))
        .border_3()
        .border_color(INK)
        .rounded(px(12.))
        .bg(CREAM)
        .text_color(INK)
}
