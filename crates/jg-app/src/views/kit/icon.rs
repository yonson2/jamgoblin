//! Icons with one thick round line, in the colour of the text.

use gpui_kit::{Hsla, Styled as _, Svg, px, svg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Back,
    Brush,
    Check,
    Command,
    Eye,
    Full,
    Gear,
    Globe,
    Laptop,
    Loop,
    Pause,
    Pencil,
    Phone,
    Play,
    Plus,
    Search,
    Send,
    Share,
    Shelf,
    Sound,
    Undo,
    Close,
}

impl Ink {
    /// In a box of 22 x 22.
    fn paths(self) -> &'static str {
        match self {
            Self::Back => r#"<path d="M12 4 5 11l7 7M6 11h12"/>"#,
            Self::Brush => {
                r#"<path d="M18.5 3.5 10 12M8.5 11.5c-3 0-3.5 2.5-3.5 4 0 1.2-1 2-2 2 1.5 1.5 6.5 1.5 8-1 .8-1.5 0-3.5-2.5-5z"/>"#
            }
            Self::Check => r#"<path d="m4 11.5 5 5L18 6"/>"#,
            Self::Command => r#"<path d="m4 5.5 5.5 5.5L4 16.5M12 17h6"/>"#,
            Self::Eye => {
                r#"<path d="M2 11s3.5-6 9-6 9 6 9 6-3.5 6-9 6-9-6-9-6z"/><circle cx="11" cy="11" r="2.5"/>"#
            }
            Self::Full => r#"<path d="M4 8V4h4M14 4h4v4M18 14v4h-4M8 18H4v-4"/>"#,
            Self::Gear => {
                r#"<circle cx="11" cy="11" r="3"/><path d="M11 2.5v3M11 16.5v3M2.5 11h3M16.5 11h3M5 5l2.1 2.1M14.9 14.9 17 17M17 5l-2.1 2.1M7.1 14.9 5 17"/>"#
            }
            Self::Loop => {
                r#"<path d="M4 11a7 7 0 0 1 12-5l2 2M18 4v4h-4M18 11a7 7 0 0 1-12 5l-2-2M4 18v-4h4"/>"#
            }
            Self::Pause => r#"<path d="M7 5v12M15 5v12" stroke-width="4"/>"#,
            Self::Pencil => r#"<path d="M4 18l1-4.5L14.5 4 18 7.5 8.5 17zM12.5 6l3.5 3.5"/>"#,
            Self::Phone => {
                r#"<rect x="6" y="2.5" width="10" height="17" rx="2.5"/><path d="M10 16.5h2"/>"#
            }
            Self::Globe => {
                r#"<circle cx="11" cy="11" r="8"/><path d="M3 11h16M11 3c-5 5-5 11 0 16M11 3c5 5 5 11 0 16"/>"#
            }
            Self::Laptop => {
                r#"<rect x="4.5" y="4.5" width="13" height="9.5" rx="1.5"/><path d="M2.5 17.5h17"/>"#
            }
            Self::Play => r#"<path d="M7 4.5v13l11-6.5z" fill="black"/>"#,
            Self::Plus => r#"<path d="M11 4v14M4 11h14"/>"#,
            Self::Search => r#"<circle cx="9.5" cy="9.5" r="5.5"/><path d="m13.8 13.8 4.7 4.7"/>"#,
            Self::Send => r#"<path d="M11 18V4M5 10l6-6 6 6"/>"#,
            Self::Share => r#"<path d="M11 14V3M7 6.5 11 2.5l4 4M4 11v7h14v-7"/>"#,
            Self::Shelf => {
                r#"<path d="M5.5 3h11v3.5h-11zM6.5 6.5C4.5 8 4 9 4 11v5.5c0 1.7 1 2.5 2.5 2.5h9c1.5 0 2.5-.8 2.5-2.5V11c0-2-.5-3-2.5-4.5"/><path d="M4.5 13.5h13"/>"#
            }
            Self::Sound => r#"<path d="M4 8.5v5h3l5 4v-13l-5 4zM15.5 8a4 4 0 0 1 0 6"/>"#,
            Self::Undo => r#"<path d="M4 9h9a5 5 0 0 1 0 10H9M4 9l4.5-4.5M4 9l4.5 4.5"/>"#,
            Self::Close => r#"<path d="m5 5 12 12M17 5 5 17"/>"#,
        }
    }
}

pub fn icon(ink: Ink, size: f32, colour: impl Into<Hsla>) -> Svg {
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 22" fill="none" stroke="black" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        ink.paths()
    );
    svg()
        .data(source.as_bytes())
        .flex_none()
        .size(px(size))
        .text_color(colour)
}
