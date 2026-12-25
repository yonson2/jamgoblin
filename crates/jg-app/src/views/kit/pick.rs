//! What the director picks: one of some cards, or one of some words.

use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Div, FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px, transparent_black,
};

use super::{Ink, drop_shadow, icon};
use crate::theme::{INK, Look};

/// A card with a name and, below it, one or more `pick_line`. The one that the director picked is mint.
pub fn pick_card(id: String, name: Div, label: String, picked: bool, look: &Look) -> Button {
    let (focus, shade) = (look.jam_text, look.shade);
    Button::new(SharedString::from(id))
        .accessibility_label(label)
        .selected(picked)
        .relative()
        .flex()
        .flex_col()
        .items_start()
        .text_left()
        .px(px(14.))
        .py(px(11.))
        .border(px(2.5))
        .border_color(look.line)
        .rounded(px(17.))
        .bg(if picked { look.mint } else { look.panel })
        .text_color(if picked { INK } else { look.text })
        .shadow(drop_shadow(4., shade))
        .cursor_pointer()
        .hover(|style| style.top(px(-1.)))
        .active(move |style| style.top(px(3.)).shadow(drop_shadow(1., shade)))
        .focus_visible(move |style| style.border_color(focus))
        .child(name)
}

/// The second line of a `pick_card`.
pub fn pick_line(text: impl Into<SharedString>, picked: bool, look: &Look) -> Div {
    div()
        .text_size(px(14.))
        .line_height(px(18.))
        .when(!picked, |line| line.text_color(look.soft))
        .child(text.into())
}

/// A small thing that the director turns on and off. More than one can be on.
pub fn toggle(id: String, ink: Option<Ink>, label: &'static str, on: bool, look: &Look) -> Button {
    let focus = look.jam_text;
    let text = if on { INK } else { look.text };
    Button::new(SharedString::from(id))
        .accessibility_label(label)
        .selected(on)
        .flex_none()
        .h(px(if ink.is_some() { 40. } else { 36. }))
        .px(px(13.))
        .gap(px(7.))
        .border(px(2.5))
        .border_color(look.line)
        .rounded(px(14.))
        .bg(if on { look.mint } else { look.panel })
        .text_color(text)
        .text_size(px(15.))
        .font_weight(FontWeight::BOLD)
        .shadow(drop_shadow(if on { 1. } else { 3. }, look.shade))
        .when(on, |button| button.top(px(2.)))
        .focus_visible(move |style| style.border_color(focus))
        .children(ink.map(|ink| icon(ink, 20., text)))
        .child(label)
}

/// The words beside each other, from `choice`.
pub fn choices(words: impl IntoIterator<Item = Button>, look: &Look) -> Div {
    div()
        .flex_none()
        .flex()
        .gap(px(4.))
        .p(px(3.))
        .border(px(2.5))
        .border_color(look.line)
        .rounded(px(16.))
        .bg(look.panel)
        .children(words)
}

/// One word to pick. `here` is the one in use.
pub fn choice(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    here: bool,
    look: &Look,
) -> Button {
    let (label, focus) = (label.into(), look.jam_text);
    Button::new(id.into())
        .accessibility_label(label.clone())
        .selected(here)
        .h(px(33.))
        .px(px(17.))
        .rounded(px(10.5))
        .border(px(2.5))
        .border_color(transparent_black())
        .text_size(px(15.))
        .font_weight(FontWeight::BOLD)
        .text_color(look.text)
        .focus_visible(move |style| style.border_color(focus))
        .when(here, |word| word.bg(look.mint).text_color(INK))
        .when(!here, gpui_kit::Styled::cursor_pointer)
        .child(label)
}
