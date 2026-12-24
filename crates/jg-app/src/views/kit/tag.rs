//! The name tag of a thing or a goblin in the game.

use gpui_kit::{Div, FontWeight, ParentElement as _, SharedString, Styled as _, div, px, rgb};

use super::{drawing, hex, ring};
use crate::theme::{CREAM, INK, Look};

/// Whose words the tag has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Goblin,
    Director,
    /// The version from before.
    Before,
}

/// `tip` is where the point under the tag is, from its left side.
pub fn tag(text: impl Into<SharedString>, voice: Voice, tip: Option<f32>, look: &Look) -> Div {
    let (ground, colour) = match voice {
        Voice::Goblin => (look.mint, INK),
        Voice::Director => (look.jam, rgb(0x00ff_ffff)),
        Voice::Before => (CREAM, INK),
    };
    let point = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="8" viewBox="0 0 14 8"><path d="M0 0h14L7 8z" fill="{}"/></svg>"#,
        hex(CREAM)
    );
    div()
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .h(px(32.))
        .px(px(13.))
        .rounded(px(16.))
        .bg(ground)
        .shadow(vec![ring(3., CREAM)])
        .text_color(colour)
        .text_size(px(14.))
        .line_height(px(18.))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .child(div().min_w_0().truncate().child(text.into()))
        .children(tip.map(|tip| {
            drawing(&point, 14., 8.)
                .absolute()
                .left(px(tip))
                .bottom(px(-10.))
        }))
}
