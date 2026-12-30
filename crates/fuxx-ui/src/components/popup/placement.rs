//! Where a popup or tip sits: a corner of it (`anchor`) at its parent's spot or at a window
//! point, nudged (`offset`), kept inside the window (`snap`), and drawn over the rest of the
//! window (`over`) when its parent would clip it.

use gpui::{
    Anchor, AnyElement, Bounds, ElementId, IntoElement, ParentElement, Pixels, Point, Size, Styled,
    anchored, deferred, div, px,
};

use crate::components::over_page::Claimed;

/// How far down the window the top panels (palette, switchers, pickers) sit.
pub const TOP_PANEL_TOP: Pixels = px(48.0);

/// How a popup is kept inside the window.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Snap {
    Off,
    Window,
    Margin(Pixels),
}

/// Where a popup or tip sits (`placed` draws it there).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    anchor: Option<Anchor>,
    at: Option<Point<Pixels>>,
    offset: Option<Point<Pixels>>,
    snap: Snap,
    /// Drawn after the rest of the window, at this priority (higher over lower).
    over: Option<usize>,
}

impl Placement {
    /// At its parent's spot: the element it is a child of (`TopLeft` there unless `anchor`).
    pub fn here() -> Self {
        Self {
            anchor: None,
            at: None,
            offset: None,
            snap: Snap::Off,
            over: None,
        }
    }

    /// At window point `at` (`flip_at` works one out for a menu at the pointer).
    pub fn at(at: Point<Pixels>) -> Self {
        Self {
            at: Some(at),
            ..Self::here()
        }
    }

    /// Which of its corners goes to the spot.
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// Moved `by` from the spot.
    pub fn offset(mut self, by: Point<Pixels>) -> Self {
        self.offset = Some(by);
        self
    }

    /// Pushed back inside the window, `margin` from its edges.
    pub fn snap(mut self, margin: Pixels) -> Self {
        self.snap = Snap::Margin(margin);
        self
    }

    /// Pushed back inside the window, right to its edges.
    pub fn snap_to_window(mut self) -> Self {
        self.snap = Snap::Window;
        self
    }

    /// Drawn over the rest of the window (after it), so no parent clips it.
    pub fn over(self) -> Self {
        self.over_at(0)
    }

    /// `over`, at `priority`: a higher one draws over a lower one (a panel beside a menu).
    pub fn over_at(mut self, priority: usize) -> Self {
        self.over = Some(priority);
        self
    }
}

/// `content` where `placement` says, its area fuxx's over any page there (`over_page`).
#[track_caller]
pub fn placed(placement: Placement, content: impl IntoElement) -> AnyElement {
    let id = ElementId::CodeLocation(*std::panic::Location::caller());
    let content = Claimed::new(id, content.into_any_element());
    let mut a = anchored();
    if let Some(anchor) = placement.anchor {
        a = a.anchor(anchor);
    }
    if let Some(at) = placement.at {
        a = a.position(at);
    }
    if let Some(by) = placement.offset {
        a = a.offset(by);
    }
    let a = match placement.snap {
        Snap::Off => a,
        Snap::Window => a.snap_to_window(),
        Snap::Margin(margin) => a.snap_to_window_with_margin(margin),
    }
    .child(content);
    match placement.over {
        None => a.into_any_element(),
        Some(0) => deferred(a).into_any_element(),
        Some(priority) => deferred(a).with_priority(priority).into_any_element(),
    }
}

/// `panel` over the window, centred `TOP_PANEL_TOP` down (the palette, the switchers, the pickers).
pub fn top_centre(panel: impl IntoElement) -> impl IntoElement {
    div()
        .absolute()
        .top(TOP_PANEL_TOP)
        .left_0()
        .right_0()
        .px_4()
        .flex()
        .justify_center()
        .child(panel)
}

/// Where a menu of `size` opened at the pointer `at` goes in `window` (its top-left corner): down
/// and right of the pointer, flipped up or left where it wouldn't fit `margin` from the window's
/// edge, then held inside those margins.
pub fn flip_at(
    at: Point<Pixels>,
    size: Size<Pixels>,
    window: Bounds<Pixels>,
    margin: Pixels,
) -> Point<Pixels> {
    let along = |p: Pixels, size: Pixels, start: Pixels, len: Pixels| {
        let (lo, hi) = (start + margin, start + len - margin);
        let p = if p + size <= hi {
            p
        } else if p - size >= lo {
            p - size
        } else {
            p
        };
        p.min(hi - size).max(lo)
    };
    Point {
        x: along(at.x, size.width, window.origin.x, window.size.width),
        y: along(at.y, size.height, window.origin.y, window.size.height),
    }
}

#[cfg(test)]
#[path = "placement_tests.rs"]
mod tests;
