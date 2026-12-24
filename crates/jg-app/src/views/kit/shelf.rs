//! The wall and the wooden shelf that the jars stand on.

use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, relative};

use crate::theme::Look;

/// Wide stripes on the wall of the home screen. It fills its parent.
pub fn wall_paper(look: &Look) -> Div {
    let stripes = (0..40).map(|stripe| {
        let colour = if stripe % 2 == 0 {
            look.wall
        } else {
            look.wall_3
        };
        div().flex_none().w(px(64.)).h_full().bg(colour)
    });
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .flex()
        .children(stripes)
}

/// A plank: light on top, dark in front. The edge is all around, or `through` the whole wall.
pub fn shelf(height: f32, through: bool, look: &Look) -> Div {
    let plank = div()
        .flex_none()
        .w_full()
        .h(px(height))
        .overflow_hidden()
        .border_color(look.line)
        .bg(look.wood_2)
        .child(div().w_full().h(relative(0.6)).bg(look.wood));
    if through {
        plank.border_y_3()
    } else {
        plank.border(px(2.5)).rounded(px(height / 2.))
    }
}
