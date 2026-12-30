//! A ring that fills clockwise from its top with a share of something, what it belongs to in its middle (chore 2026-12-30:
//! an agent's usage in the bottom row). Quads only: a painted path costs a whole-window pass (`strokes`). Must not: say what
//! the share is of, or choose its colour.

use std::f32::consts::{FRAC_PI_2, TAU};

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{AnyElement, Div, canvas, div, prelude::*, px};

use super::strokes;
use crate::theme::hsla;

/// A ring's size across, its line's width, and the colours of the line and of what is filled.
#[derive(Clone, Copy, Debug)]
pub struct RingLook {
    pub size: f32,
    pub line: f32,
    pub track: Rgb,
    pub ink: Rgb,
}

/// The filled arc for `used` percent: its start (the top) and its end in radians, y down, so clockwise. None: nothing used.
pub fn arc_of(used: u8) -> Option<(f32, f32)> {
    let share = f32::from(used.min(100)) / 100.0;
    (share > 0.0).then_some((-FRAC_PI_2, -FRAC_PI_2 + share * TAU))
}

/// The ring round `inside`, filled for `used` percent (none: not known, the line alone).
pub fn ring(used: Option<u8>, look: RingLook, inside: Option<AnyElement>) -> Div {
    let whole = || div().absolute().top_0().left_0().size_full();
    let track = whole()
        .rounded_full()
        .border(px(look.line))
        .border_color(hsla(look.track));
    let filled = used.and_then(arc_of).map(|(from, to)| {
        let paint = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let centre = bounds.center();
                let centre = (f32::from(centre.x), f32::from(centre.y));
                let mut pts = Vec::new();
                strokes::arc(&mut pts, centre, (look.size - look.line) / 2.0, from, to);
                strokes::paint(window, &pts, look.line, hsla(look.ink));
            },
        );
        whole().child(paint.size_full())
    });
    div()
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(look.size))
        .child(track)
        .children(filled)
        .children(inside)
}

#[cfg(test)]
#[path = "ring_tests.rs"]
mod tests;
