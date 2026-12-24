//! Pec's apron: the notes on canvas, with a pocket to write in and the tools in it.

use gpui_kit::base::Button;
use gpui_kit::{
    App, ClickEvent, Div, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};

use super::{drawing, drop_shadow, stitches, title};
use crate::theme::{INK, Look};

/// `log` is the notes, and `pocket` is what stands in the pocket. The apron fills its parent.
pub fn apron(
    name: impl Into<SharedString>,
    log: impl IntoElement,
    tools: impl IntoIterator<Item = Button>,
    pocket: impl IntoElement,
    look: &Look,
) -> Div {
    let tools: Vec<Button> = tools.into_iter().collect();
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .border_3()
        .border_color(look.line)
        .rounded(px(26.))
        .bg(look.cloth)
        .text_color(look.text)
        .shadow(drop_shadow(6., look.shade))
        .child(stitches(5., 17., look))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .pt(px(20.))
                .px(px(22.))
                .pb(px(8.))
                .child(button(look))
                .child(title(name, 21.))
                .child(button(look)),
        )
        .child(div().flex_1().min_h_0().px(px(20.)).pb(px(14.)).child(log))
        .child(
            div()
                .relative()
                .flex_none()
                .mt(px(if tools.is_empty() { 0. } else { 44. }))
                .mx(px(18.))
                .mb(px(18.))
                .child(
                    // Behind the pocket, so the tools stand in it.
                    div()
                        .absolute()
                        .left(px(22.))
                        .top(px(-38.))
                        .flex()
                        .gap(px(7.))
                        .children(tools),
                )
                .child(
                    div()
                        .relative()
                        .border(px(2.5))
                        .border_color(look.line)
                        .rounded(px(8.))
                        .rounded_b(px(22.))
                        .bg(look.field)
                        .p(px(12.))
                        .child(stitches(3., 4., look).rounded_b(px(16.)).opacity(0.65))
                        .child(div().relative().child(pocket)),
                ),
        )
}

/// A wooden button of the straps.
fn button(look: &Look) -> impl IntoElement + use<> {
    drawing(
        &format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" fill="#975339" stroke="{0}" stroke-width="2.5"/><circle cx="9" cy="12" r="1.7" fill="{0}"/><circle cx="15" cy="12" r="1.7" fill="{0}"/></svg>"##,
            super::hex(look.shade)
        ),
        24.,
        24.,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pencil,
    Brush,
    Wrench,
}

/// A tool in the pocket. The one in use stands higher.
pub fn tool(
    id: &'static str,
    label: &'static str,
    tool: Tool,
    in_use: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let paths = match tool {
        Tool::Pencil => {
            r##"<path d="M8 20h16v40H8z" fill="#ffb315"/><path d="M13.5 20v40M18.5 20v40" stroke-width="1.8" opacity=".6"/><path d="M8 14h16v7H8z" fill="#c8c0b9"/><path d="M8 14V8c0-4 3-5 8-5s8 1 8 5v6z" fill="#ff7995"/>"##
        }
        Tool::Brush => {
            r##"<path d="M12 26h8v34h-8z" fill="#975339"/><path d="M10 20h12v8H10z" fill="#c8c0b9"/><path d="M16 2c6 6 8 10 7 18H9C8 12 10 8 16 2z" fill="#d21560"/><path d="M13 14c0-2 1-4 2-5" stroke="#ffb8e3" stroke-width="2.2"/>"##
        }
        Tool::Wrench => {
            r##"<path d="M12 60V26C5 23 3 14 8 7l3-2v9h10V5l3 2c5 7 3 16-4 19v34z" fill="#c8c0b9"/>"##
        }
    };
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="60" viewBox="0 0 32 60" fill="none" stroke="{}" stroke-width="2.5" stroke-linejoin="round" stroke-linecap="round">{paths}</svg>"#,
        super::hex(INK)
    );
    Button::new(id)
        .accessibility_label(label)
        .relative()
        .top(px(if in_use { -12. } else { 0. }))
        .w(px(32.))
        .h(px(56.))
        .cursor_pointer()
        .hover(move |style| style.top(px(if in_use { -12. } else { -5. })))
        .on_click(on_click)
        .child(drawing(&source, 32., 60.))
}
