//! The button: paper with an ink edge that goes down when you press it.

use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Rgba, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, rgb, transparent_black,
};

use super::{Ink, drop_shadow, icon, ring};
use crate::theme::{INK, Look};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Paper,
    /// The one main action of a screen.
    Jam,
    /// What the goblins offer.
    Mint,
    /// No edge, for the smallest action.
    Quiet,
}

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct InkButton {
    id: ElementId,
    /// Also the name of a button that shows only its icon.
    label: SharedString,
    icon: Option<Ink>,
    key: Option<&'static str>,
    kind: Kind,
    height: f32,
    icon_only: bool,
    round: bool,
    disabled: bool,
    on_click: Option<OnClick>,
}

impl InkButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            key: None,
            kind: Kind::Paper,
            height: 44.,
            icon_only: false,
            round: false,
            disabled: false,
            on_click: None,
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: Ink) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows only the icon.
    #[must_use]
    pub fn icon_only(mut self, icon: Ink) -> Self {
        self.icon_only = true;
        self.icon(icon)
    }

    /// A round button with only an icon, for play and pause.
    #[must_use]
    pub fn round(mut self, icon: Ink) -> Self {
        self.round = true;
        self.height = 50.;
        self.icon_only(icon)
    }

    /// The key that does the same.
    #[must_use]
    pub fn key(mut self, key: &'static str) -> Self {
        self.key = Some(key);
        self
    }

    #[must_use]
    pub fn jam(mut self) -> Self {
        self.kind = Kind::Jam;
        self
    }

    #[must_use]
    pub fn mint(mut self) -> Self {
        self.kind = Kind::Mint;
        self
    }

    #[must_use]
    pub fn quiet(mut self) -> Self {
        self.kind = Kind::Quiet;
        self
    }

    #[must_use]
    pub fn big(mut self) -> Self {
        self.height = 54.;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(on_click));
        self
    }
}

impl RenderOnce for InkButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = Look::of(cx);
        let white: Rgba = rgb(0x00ff_ffff);
        let (ground, text) = match self.kind {
            Kind::Paper => (look.panel, look.text),
            Kind::Jam => (look.jam, white),
            Kind::Mint => (look.mint, INK),
            Kind::Quiet => (
                Rgba {
                    a: 0.,
                    ..look.panel
                },
                look.text,
            ),
        };
        let edged = self.kind != Kind::Quiet;
        let big = self.height > 50.;
        let radius = if self.round {
            self.height / 2.
        } else if big {
            18.
        } else {
            15.
        };
        let focus = look.jam_text;
        Button::new(self.id)
            .accessibility_label(self.label.clone())
            .disabled(self.disabled)
            .flex_none()
            .h(px(self.height))
            .when(self.icon_only, |button| button.w(px(self.height)))
            .when(!self.icon_only, |button| {
                button.px(px(if big { 24. } else { 18. }))
            })
            .gap(px(9.))
            .border(px(2.5))
            .rounded(px(radius))
            .bg(ground)
            .text_color(text)
            .text_size(px(if big { 17. } else { 15. }))
            .font_weight(FontWeight::BOLD)
            .whitespace_nowrap()
            .map(|button| {
                if edged {
                    button
                        .border_color(look.line)
                        .when(!self.disabled, |button| {
                            button.shadow(drop_shadow(4., look.shade))
                        })
                } else {
                    button.border_color(transparent_black())
                }
            })
            .when(self.disabled, |button| button.opacity(0.5))
            .when(!self.disabled, |button| {
                button
                    .cursor_pointer()
                    .hover(move |style| {
                        if edged {
                            style
                        } else {
                            style.bg(Rgba { a: 0.12, ..text })
                        }
                    })
                    .active(move |style| {
                        let style = style.top(px(3.));
                        if edged {
                            style.shadow(drop_shadow(1., look.shade))
                        } else {
                            style
                        }
                    })
            })
            .focus_visible(move |style| {
                let mut shadows = drop_shadow(if edged { 4. } else { 0. }, look.shade);
                shadows.insert(0, ring(4., focus));
                style.shadow(shadows)
            })
            .when_some(self.on_click, |button, on_click| button.on_click(on_click))
            .children(self.icon.map(|ink| {
                let size = if self.round || big { 24. } else { 22. };
                icon(ink, size, text)
            }))
            .when(!self.icon_only, |button| button.child(self.label))
            .children(self.key.map(|key| {
                div()
                    .px(px(7.))
                    .py(px(3.))
                    .rounded(px(7.))
                    .bg(Rgba { a: 0.2, ..text })
                    .text_size(px(12.))
                    .line_height(px(14.))
                    .child(key)
            }))
    }
}
