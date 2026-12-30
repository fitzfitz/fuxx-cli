//! The popup's motion: the light that glides to the next row, the height that follows what the popup holds, a step that
//! comes in from the side. Nothing waits for any of it.
//!
//! Must not: know what a row or a step is.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Style, Window, px, size,
};

/// The light's way to the next row, and a step's to its place.
pub(super) const GLIDE: u64 = 130;
pub(super) const STEP: u64 = 220;
/// How far a step comes from.
pub(super) const ASIDE: f32 = 10.0;

/// How long the height takes from one to another: longer the further, within limits.
pub(super) fn height_ms(from: f32, to: f32) -> u64 {
    let far = ((to - from).abs() / 600.0).min(1.0);
    150 + (70.0 * far).round() as u64
}

/// A number on its way to another.
#[derive(Clone, Debug, Default)]
pub(super) struct Glide {
    from: f32,
    to: f32,
    ms: u64,
    /// None: it is there.
    began: Option<Instant>,
}

impl Glide {
    /// It is at `to`, at once.
    pub(super) fn put(&mut self, to: f32) {
        (self.to, self.began) = (to, None);
    }

    /// It goes to `to` in `ms` from where it is `now`; `still`: at once.
    pub(super) fn aim(&mut self, to: f32, ms: u64, still: bool, now: Instant) {
        if still {
            self.put(to);
        } else if self.to != to {
            self.from = self.at(now);
            (self.to, self.ms, self.began) = (to, ms, Some(now));
        }
    }

    pub(super) fn at(&self, now: Instant) -> f32 {
        let Some(began) = self.began.filter(|_| self.moving(now)) else {
            return self.to;
        };
        let t = now.duration_since(began).as_secs_f32() * 1000.0 / self.ms as f32;
        self.from + (self.to - self.from) * gpui::ease_out_quint()(t)
    }

    pub(super) fn moving(&self, now: Instant) -> bool {
        (self.began).is_some_and(|at| now.duration_since(at) < Duration::from_millis(self.ms))
    }
}

/// `child`, `width` wide, in a box whose height glides to the child's. The child is told that height, so what may shrink
/// in it does and its foot stays at the box's.
pub(super) struct Follow {
    child: AnyElement,
    width: f32,
    height: Rc<RefCell<Glide>>,
    still: bool,
}

impl Follow {
    pub(super) fn new(
        child: impl IntoElement,
        width: f32,
        height: Rc<RefCell<Glide>>,
        still: bool,
    ) -> Self {
        Self {
            child: child.into_any_element(),
            width,
            height,
            still,
        }
    }
}

impl IntoElement for Follow {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Follow {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let width = px(self.width);
        let wide = AvailableSpace::Definite(width);
        let own = size(wide, AvailableSpace::MaxContent);
        let to = f32::from(self.child.layout_as_root(own, window, cx).height);
        let now = Instant::now();
        let mut height = self.height.borrow_mut();
        let ms = height_ms(height.at(now), to);
        height.aim(to, ms, self.still, now);
        let tall = px(height.at(now));
        if height.moving(now) {
            window.request_animation_frame();
            let given = size(wide, AvailableSpace::Definite(tall));
            self.child.layout_as_root(given, window, cx);
        }
        let style = Style {
            size: size(width.into(), tall.into()),
            flex_shrink: 0.0,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.child.prepaint_at(bounds.origin, window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.child.paint(window, cx);
        });
    }
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
