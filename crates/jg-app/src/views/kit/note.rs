//! What is on the apron: the director's notes, Pec's words, and the versions from before.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Corners, Div, FontWeight, ImageSource, IntoElement, ParentElement as _, Styled as _, div, px,
};

use super::{Fill, face, framed, version_jar};
use crate::theme::{CREAM, INK, Look};

/// A note of the director, with the picture that they pointed at and its time in the game.
pub fn note(text: impl IntoElement, picture: Option<(ImageSource, String)>, look: &Look) -> Div {
    div()
        .self_end()
        .flex_none()
        .w(px(236.))
        .overflow_hidden()
        .border(px(2.5))
        .border_color(look.line)
        .rounded(px(16.))
        .bg(look.field)
        .when_some(picture, |note, (picture, time)| {
            note.child(
                div()
                    .relative()
                    .h(px(92.))
                    .border_b(px(2.5))
                    .border_color(look.line)
                    .child(framed(
                        picture,
                        Corners {
                            top_left: px(13.5),
                            top_right: px(13.5),
                            bottom_left: px(0.),
                            bottom_right: px(0.),
                        },
                    ))
                    .child(
                        div()
                            .absolute()
                            .left(px(8.))
                            .bottom(px(8.))
                            .px(px(7.))
                            .py(px(3.))
                            .rounded(px(8.))
                            .bg(INK)
                            .text_color(CREAM)
                            .text_size(px(12.))
                            .line_height(px(14.))
                            .font_weight(FontWeight::BOLD)
                            .child(time),
                    ),
            )
        })
        .child(div().px(px(12.)).pt(px(8.)).pb(px(10.)).child(text))
}

/// What Pec says, with Pec's face.
pub fn say(words: impl IntoElement, look: &Look) -> Div {
    line(face(look), words)
}

/// More from Pec, under the first words.
pub fn say_more(words: impl IntoElement) -> Div {
    line(div().flex_none().w(px(42.)), words)
}

fn line(first: Div, words: impl IntoElement) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(10.))
        .child(first)
        .child(div().flex_1().min_w_0().pt(px(4.)).child(words))
}

/// One line about a version from before.
pub fn old(version: &str, words: &str, look: &Look) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .pl(px(4.))
        .text_size(px(14.))
        .text_color(look.soft)
        .child(version_jar(Fill::Full, None, false, 24., look))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x(px(5.))
                .child(
                    div()
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(format!("{version}.")),
                )
                .child(words.to_owned()),
        )
}
