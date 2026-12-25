//! A wide screen in its place: as large as the place lets it be, and never another shape.

use std::panic::Location;

use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Style, Window, point, px, relative, size,
};

/// The largest rectangle of one shape in its place.
pub struct Fit {
    ratio: f32,
    edge: Pixels,
    down: f32,
    child: AnyElement,
}

/// `ratio` is the width by the height of what is inside an edge of this many points. The child fills
/// the rectangle, edge and all.
pub fn fit(ratio: f32, edge: f32, child: impl IntoElement) -> Fit {
    Fit {
        ratio,
        edge: px(edge),
        down: 0.5,
        child: child.into_any_element(),
    }
}

impl Fit {
    /// At the top of its place, not in the middle.
    #[must_use]
    pub fn top(mut self) -> Self {
        self.down = 0.;
        self
    }

    fn inside(&self, place: Bounds<Pixels>) -> Bounds<Pixels> {
        let edges = self.edge * 2.;
        let height = (place.size.height - edges).max(px(0.));
        let width = (place.size.width - edges).max(px(0.));
        let width = width.min(height * self.ratio);
        let own = size(width + edges, width / self.ratio + edges);
        let left = (place.size.width - own.width) / 2.;
        let top = (place.size.height - own.height) * self.down;
        Bounds {
            origin: place.origin + point(left, top),
            size: own,
        }
    }
}

impl Element for Fit {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let own = self.inside(bounds);
        self.child
            .prepaint_as_root(own.origin, own.size.map(Into::into), window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::div;

    #[test]
    fn it_keeps_its_shape_in_every_place() {
        let place = |width, height| Bounds {
            origin: point(px(10.), px(10.)),
            size: size(px(width), px(height)),
        };
        let screen = fit(2., 5., div());
        let wide = screen.inside(place(410., 110.));
        assert_eq!(wide.size, size(px(210.), px(110.)));
        assert_eq!(wide.origin, point(px(110.), px(10.)));
        let high = screen.inside(place(210., 310.));
        assert_eq!(high.size, size(px(210.), px(110.)));
        assert_eq!(high.origin, point(px(10.), px(110.)));
        assert_eq!(screen.top().inside(place(210., 310.)).origin.y, px(10.));
    }
}
