//! The areas of a page that are fuxx's (`fuxx_ui::components::over_page`): popups, tooltips and resize strips over it.
//! A page view's `Cut` keeps them: what is left of the page without them (`kept`), and the mask that draws only that.
//!
//! The areas may lie over each other (a tooltip over a panel), so they can't simply be holes in one path: where two
//! met, the page would be back. macOS joins paths itself only from 13, and fuxx runs on 11. Must not: know what is
//! drawn in an area.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null;
use std::rc::Rc;

use gpui::{Bounds, Pixels, Point};
use objc2::encode::{Encoding, RefEncode};
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{Message, class, msg_send};
use objc2_app_kit::NSView;
use objc2_foundation::{NSPoint, NSRect, NSSize};

use fuxx_ui::components::over_page::{self, Area, Gives};

/// How tall a row of a rounded corner is: a pixel of a Retina screen.
const ROW: f64 = 0.5;

/// The areas over the page at `page`, from the page's own top left corner.
fn over(page: Bounds<Pixels>, areas: &[Area]) -> Vec<Area> {
    let here = |a: &&Area| a.bounds.intersects(&page);
    let moved = |a: &Area| Area {
        bounds: Bounds::new(a.bounds.origin - page.origin, a.bounds.size),
        ..*a
    };
    areas.iter().filter(here).map(moved).collect()
}

/// Whether the mouse at `at` (from the page's top left corner) is over one of `gaps`. The wheel over a strip is the
/// page's: a strip takes presses.
fn in_gap(gaps: &[Area], at: Point<Pixels>, wheel: bool) -> bool {
    let takes = |a: &&Area| !(wheel && a.gives == Gives::Presses);
    gaps.iter().filter(takes).any(|a| a.bounds.contains(&at))
}

/// What a page view lets go of.
#[derive(Default)]
pub(super) struct Cut {
    /// Where the page was last placed, in GPUI's coordinates; None: not over a pane of fuxx's.
    place: Cell<Option<Bounds<Pixels>>>,
    /// The areas over it that are fuxx's, from its top left corner.
    gaps: RefCell<Vec<Area>>,
    /// The size it is masked for; None: it is whole.
    masked: Cell<Option<NSSize>>,
}

impl Cut {
    /// `view` is at `place` now.
    pub(super) fn place(&self, place: Option<Bounds<Pixels>>, view: &NSView) {
        self.place.set(place);
        self.again(view);
    }

    pub(super) fn is_masked(&self) -> bool {
        self.masked.get().is_some()
    }

    /// `at` (from the page's top left corner) in GPUI's coordinates.
    pub(super) fn in_window(&self, at: Point<Pixels>) -> Option<Point<Pixels>> {
        self.place.get().map(|place| place.origin + at)
    }

    /// Whether what the mouse does at `at` is fuxx's (`wheel`: it scrolls).
    pub(super) fn lets_go_of(&self, at: Point<Pixels>, wheel: bool) -> bool {
        in_gap(&self.gaps.borrow(), at, wheel)
    }

    /// Let go of the areas that are fuxx's now, and take back those that no longer are. AppKit is only told of a change.
    pub(super) fn again(&self, view: &NSView) {
        let place = self.place.get();
        let gaps = place.map_or_else(Vec::new, |p| over(p, &over_page::areas()));
        let size = view.frame().size;
        let masked = self.masked.get();
        if *self.gaps.borrow() == gaps && masked.is_none_or(|s| s == size) {
            return;
        }
        let kept = kept(size, &gaps);
        self.gaps.replace(gaps);
        if kept.is_none() && masked.is_none() {
            return;
        }
        self.masked.set(kept.as_ref().map(|_| size));
        let scale = view.window().map_or(2.0, |w| w.backingScaleFactor());
        let mask = kept.map(|kept| mask(size, &kept, scale));
        // SAFETY: main thread; the view's own layer, given a new mask with no superlayer, or none.
        unsafe {
            let layer: Option<Retained<AnyObject>> = msg_send![view, layer];
            if let Some(layer) = layer {
                let _: () = msg_send![&layer, setMask: mask.as_deref()];
            }
        }
    }
}

/// Cuts `view` again when what is over it changes, for as long as the answer is kept (it doesn't keep the view).
pub(super) fn watched<V: Message + AsRef<NSView> + 'static>(
    view: &Retained<V>,
    cut: fn(&V) -> &Cut,
) -> Rc<dyn Fn()> {
    let view = Weak::from_retained(view);
    let again: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(view) = view.load() {
            cut(&view).again((*view).as_ref());
        }
    });
    over_page::watch(&again);
    again
}

/// A rounded hole: its sides and its corners' radius.
struct Hole {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    radius: f64,
}

impl Hole {
    fn of(area: &Area) -> Option<Hole> {
        let Gives::All { radius } = area.gives else {
            return None;
        };
        let points = |p: Pixels| f64::from(f32::from(p));
        let b = area.bounds;
        let half = points(b.size.width.min(b.size.height)) / 2.0;
        Some(Hole {
            left: points(b.left()),
            top: points(b.top()),
            right: points(b.right()),
            bottom: points(b.bottom()),
            radius: points(radius).min(half).max(0.0),
        })
    }

    /// Where the rows it is cut in begin and end.
    fn rows(&self) -> impl Iterator<Item = f64> {
        let steps = (self.radius / ROW).ceil() as usize;
        let into = move |i: usize| (i as f64 * ROW).min(self.radius);
        (0..=steps).flat_map(move |i| [self.top + into(i), self.bottom - into(i)])
    }

    /// What it takes of the line at `y`, if anything.
    fn at(&self, y: f64) -> Option<(f64, f64)> {
        if y <= self.top || y >= self.bottom {
            return None;
        }
        let into_corner = self.radius - (y - self.top).min(self.bottom - y);
        let inset = if into_corner > 0.0 {
            self.radius - (self.radius.powi(2) - into_corner.powi(2)).sqrt()
        } else {
            0.0
        };
        Some((self.left + inset, self.right - inset))
    }
}

/// What a page of `size` still draws with `gaps` cut out of it, as rectangles from its top left corner; None: all of it.
fn kept(size: NSSize, gaps: &[Area]) -> Option<Vec<NSRect>> {
    let holes: Vec<Hole> = gaps.iter().filter_map(Hole::of).collect();
    if holes.is_empty() {
        return None;
    }
    let mut rows: Vec<f64> = holes.iter().flat_map(Hole::rows).collect();
    rows.retain(|y| *y > 0.0 && *y < size.height);
    rows.extend([0.0, size.height]);
    rows.sort_by(f64::total_cmp);
    rows.dedup();
    let mut left = Vec::new();
    for row in rows.windows(2) {
        let (top, bottom) = (row[0], row[1]);
        let mut taken: Vec<(f64, f64)> = (holes.iter())
            .filter_map(|h| h.at((top + bottom) / 2.0))
            .collect();
        taken.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut from = 0.0;
        let mut keep = |from: f64, to: f64| {
            let to = to.min(size.width);
            if to > from {
                let part = NSSize::new(to - from, bottom - top);
                left.push(NSRect::new(NSPoint::new(from, top), part));
            }
        };
        for (start, end) in taken {
            keep(from, start);
            from = f64::max(from, end);
        }
        keep(from, size.width);
    }
    Some(left)
}

/// CoreGraphics' path, only ever behind a pointer.
#[repr(C)]
struct CGPath {
    _opaque: [u8; 0],
}

// SAFETY: how Objective-C names a `CGPathRef`.
unsafe impl RefEncode for CGPath {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGPath", &[]));
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPathCreateMutable() -> *mut CGPath;
    fn CGPathAddRect(path: *mut CGPath, transform: *const c_void, rect: NSRect);
    fn CGPathRelease(path: *mut CGPath);
}

/// A mask that draws only `kept` of a page of `size`, on a screen of `scale` pixels a point. The page's layer counts
/// from its top, as `kept` does (a web view is flipped).
fn mask(size: NSSize, kept: &[NSRect], scale: f64) -> Retained<AnyObject> {
    // SAFETY: a new CAShapeLayer, its own setters with values of their types; the layer copies the path, which is
    // released once here.
    unsafe {
        let path = CGPathCreateMutable();
        for part in kept {
            CGPathAddRect(path, null(), *part);
        }
        let layer: Retained<AnyObject> = msg_send![class!(CAShapeLayer), new];
        let whole = NSRect::new(NSPoint::new(0.0, 0.0), size);
        let _: () = msg_send![&layer, setFrame: whole];
        let _: () = msg_send![&layer, setContentsScale: scale];
        let _: () = msg_send![&layer, setPath: path.cast_const()];
        CGPathRelease(path);
        layer
    }
}

#[cfg(test)]
#[path = "gaps_tests.rs"]
mod tests;
