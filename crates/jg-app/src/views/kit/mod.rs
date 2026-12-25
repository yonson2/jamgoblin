//! The look: small elements that know nothing about a game (`docs/art/style.md`, section 5).

mod apron;
mod button;
mod crew;
mod fit;
mod icon;
mod jar;
pub mod motion;
mod note;
mod pick;
mod shelf;
mod tag;

use std::sync::Arc;

use gpui_kit::{
    BoxShadow, Corners, Div, FontWeight, Image, ImageFormat, ImageSource, Img, ObjectFit,
    ParentElement as _, Pixels, Rgba, SharedString, Styled, StyledImage as _, Window, div, img,
    linear_color_stop, linear_gradient, point, px,
};

pub use apron::{Tool, apron, tool};
pub use button::InkButton;
pub use crew::{Pose, crew, crew_at_work, face};
pub use fit::{Fit, fit};
pub use icon::{Ink, icon};
pub use jar::{Cloth, Fill, Pattern, game_jar, game_look, game_name, version_jar};
pub use note::{note, old, say, say_more};
pub use pick::{choice, choices, pick_card, pick_line, toggle};
pub use shelf::{shelf, wall_paper};
pub use tag::{Voice, tag};

use crate::theme::{FONT, Look, TITLE_FONT};

pub const TOP_BAR: f32 = 70.;
/// Where macOS draws the buttons of the window: in the middle of the bar.
pub const LIGHTS: (f32, f32) = (22., 28.);

/// The whole window of a screen, from the top down.
pub fn room(look: &Look) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(look.wall)
        .text_color(look.text)
        .text_size(px(15.))
        .line_height(px(21.))
        .font_family(FONT)
        .font_weight(FontWeight::MEDIUM)
}

/// The bar on top of a screen. On macOS the buttons of the window stand in it.
pub fn top_bar(window: &Window) -> Div {
    let lights = cfg!(target_os = "macos") && !window.is_fullscreen();
    div()
        .flex_none()
        .h(px(TOP_BAR))
        .pl(px(if lights { 98. } else { 24. }))
        .pr(px(24.))
        .flex()
        .items_center()
        .gap(px(14.))
}

/// The soft edge where a list goes under what is above it. It stands in a `relative` parent.
pub fn soft_edge(ground: Rgba) -> Div {
    soft(180., ground).top_0()
}

/// The same at the foot of a list.
pub fn soft_foot(ground: Rgba) -> Div {
    soft(0., ground).bottom_0()
}

fn soft(angle: f32, ground: Rgba) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .h(px(26.))
        .bg(linear_gradient(
            angle,
            linear_color_stop(ground, 0.),
            linear_color_stop(Rgba { a: 0., ..ground }, 1.),
        ))
}

/// A name or a title.
pub fn title(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .font_family(TITLE_FONT)
        .text_size(px(size))
        .line_height(px(size * 1.12))
        .child(text.into())
}

/// The hard shadow, straight down.
pub fn drop_shadow(height: f32, colour: Rgba) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: colour.into(),
        offset: point(px(0.), px(height)),
        blur_radius: px(0.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// A line around an element, outside its border.
fn ring(width: f32, colour: Rgba) -> BoxShadow {
    BoxShadow {
        color: colour.into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(width),
        inset: false,
    }
}

/// Paper with an ink edge.
pub fn card(look: &Look) -> Div {
    div()
        .border_3()
        .border_color(look.line)
        .rounded(px(24.))
        .bg(look.panel)
        .text_color(look.text)
        .shadow(drop_shadow(6., look.shade))
}

/// A picture that fills its frame. A frame does not cut its corners, so the picture has its own.
/// It fills its nearest `relative` parent.
pub fn framed(source: ImageSource, corners: Corners<Pixels>) -> Img {
    img(source)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .object_fit(ObjectFit::Cover)
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .rounded_bl(corners.bottom_left)
        .rounded_br(corners.bottom_right)
}

/// The dashed line between two parts of a card.
pub fn seam(look: &Look) -> Div {
    div()
        .flex_none()
        .w_full()
        .border_t_2()
        .border_dashed()
        .border_color(look.stitch)
}

/// The dashed thread inside the edge of the apron.
fn stitches(inset: f32, radius: f32, look: &Look) -> Div {
    div()
        .absolute()
        .top(px(inset))
        .bottom(px(inset))
        .left(px(inset))
        .right(px(inset))
        .border_2()
        .border_dashed()
        .border_color(look.stitch)
        .rounded(px(radius))
}

/// A drawing with its own colours.
fn drawing(source: &str, width: f32, height: f32) -> Img {
    let image = Image::from_bytes(ImageFormat::Svg, source.as_bytes().to_vec());
    img(Arc::new(image)).flex_none().w(px(width)).h(px(height))
}

/// A ring that a hand drew around something.
pub fn ring_drawing(width: f32, height: f32, look: &Look) -> Img {
    // Room for the thick line.
    let at = |x: f32, y: f32| {
        let (x, y) = (7. + x * (width - 14.), 7. + y * (height - 14.));
        format!("{x:.1} {y:.1}")
    };
    let path = format!(
        "M{}C{} {} {}S{} {}S{} {}S{} {}",
        // The end crosses the start, as with a pencil.
        at(0.2, 0.28),
        at(0.3, 0.1),
        at(0.5, 0.),
        at(0.68, 0.06),
        at(1.04, 0.4),
        at(0.94, 0.68),
        at(0.6, 1.04),
        at(0.34, 0.95),
        at(-0.08, 0.3),
        at(0.34, 0.02),
    );
    let line = |colour: &str, thick: f32| {
        format!(
            r#"<path d="{path}" stroke="{colour}" stroke-width="{thick}" stroke-linecap="round"/>"#
        )
    };
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" fill="none">{}{}</svg>"#,
        line(&hex(crate::theme::CREAM), 8.5),
        line(&hex(look.jam), 4.5),
    );
    drawing(&source, width, height)
}

fn hex(colour: Rgba) -> String {
    format!("#{:06x}", u32::from(colour) >> 8)
}
