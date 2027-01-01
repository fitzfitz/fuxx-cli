//! A ring that fills clockwise from its top with a share of something, what it belongs to in its middle (chore 2026-12-30:
//! an agent's usage in the bottom row). Drawn as SVG masks: a painted path costs a whole-window pass, and the dots of
//! `strokes` are each moved to whole pixels, which made so small a ring jagged (chore 2027-01-01). Must not: say what the
//! share is of, or choose its colour.

use std::f32::consts::{FRAC_PI_2, TAU};

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{
    AnyElement, App, Bounds, Div, Pixels, TransformationMatrix, Window, canvas, div, prelude::*, px,
};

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

/// The drawing of the first `used` percent of a ring `size` across, its line `line` wide with round ends: a mask, its colour
/// given when it is painted. None: nothing used.
fn arc_svg(used: u8, size: f32, line: f32) -> Option<String> {
    let (from, to) = arc_of(used)?;
    let (c, r) = (size / 2.0, (size - line) / 2.0);
    let shape = if used >= 100 {
        // An arc that ends where it starts is no arc in SVG.
        format!("<circle cx=\"{c}\" cy=\"{c}\" r=\"{r}\"/>")
    } else {
        let at = |a: f32| (c + r * a.cos(), c + r * a.sin());
        let ((x0, y0), (x1, y1)) = (at(from), at(to));
        let large = u8::from(used > 50);
        format!("<path d=\"M{x0} {y0}A{r} {r} 0 {large} 1 {x1} {y1}\"/>")
    };
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" fill=\"none\" \
         stroke=\"#000\" stroke-width=\"{line}\" stroke-linecap=\"round\">{shape}</svg>"
    ))
}

/// Paint the first `used` percent of a ring `line` wide into `bounds`, in `color`. GPUI keeps each share's mask by its name,
/// whatever its colour.
fn paint_arc(
    window: &mut Window,
    cx: &App,
    bounds: Bounds<Pixels>,
    (used, line): (u8, f32),
    color: Rgb,
) {
    let size = f32::from(bounds.size.width);
    let Some(svg) = arc_svg(used, size, line) else {
        return;
    };
    let name = format!("ring/{size}/{line}/{used}").into();
    let unit = TransformationMatrix::unit();
    let drawn = window.paint_svg(bounds, name, Some(svg.as_bytes()), unit, hsla(color), cx);
    debug_assert!(drawn.is_ok(), "a ring's own drawing: {drawn:?}");
}

/// The ring round `inside`, filled for `used` percent (none: not known, the line alone).
pub fn ring(used: Option<u8>, look: RingLook, inside: Option<AnyElement>) -> Div {
    let line = canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            paint_arc(window, cx, bounds, (100, look.line), look.track);
            let used = used.unwrap_or(0).min(100);
            paint_arc(window, cx, bounds, (used, look.line), look.ink);
        },
    );
    div()
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(look.size))
        .child(line.absolute().top_0().left_0().size_full())
        .children(inside)
}

#[cfg(test)]
#[path = "ring_tests.rs"]
mod tests;
