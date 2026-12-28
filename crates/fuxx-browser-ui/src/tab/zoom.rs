//! The page's zoom: Safari's steps, and which one a key goes to. Must not: touch the page.

/// The page zoom steps (Safari's), smallest to largest: ⌘= / ⌘- move between them and stop at
/// the ends.
pub(super) const ZOOM_STEPS: [f64; 13] = [
    0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0,
];

/// Which way ⌘= / ⌘- / ⌘0 take a page's zoom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zoom {
    In,
    Out,
    Reset,
}

/// How far from a step a zoom may be and still be that step (WebKit hands back its own rounding).
const ZOOM_SLACK: f64 = 0.001;

/// A page's zoom after `zoom` from `current`: the next step up or down (from between two steps,
/// the next one that way), never past the ends; actual size for `Reset`, or when `current` is
/// no zoom at all.
pub fn zoomed(current: f64, zoom: Zoom) -> f64 {
    let (smallest, largest) = (ZOOM_STEPS[0], ZOOM_STEPS[ZOOM_STEPS.len() - 1]);
    if !current.is_finite() {
        return 1.0;
    }
    match zoom {
        Zoom::Reset => 1.0,
        Zoom::In => ZOOM_STEPS
            .into_iter()
            .find(|step| *step > current + ZOOM_SLACK)
            .unwrap_or(largest),
        Zoom::Out => ZOOM_STEPS
            .into_iter()
            .rev()
            .find(|step| *step < current - ZOOM_SLACK)
            .unwrap_or(smallest),
    }
}

#[cfg(test)]
#[path = "zoom_tests.rs"]
mod tests;
