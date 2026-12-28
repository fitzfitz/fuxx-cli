//! An icon in a box of its own, as the bars and panels draw theirs. Must not: know which bar.

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{Div, div, prelude::*, px};

use super::{Icon, icon};
use crate::theme::hsla;

/// A bar's icon, points.
pub const GLYPH: f32 = 12.0;

/// `kind` in `color`, in a 12 px box.
pub fn glyph(kind: Icon, color: Rgb) -> Div {
    glyph_sized(kind, color, GLYPH)
}

/// `kind` in `color`, in a `size` px box.
pub fn glyph_sized(kind: Icon, color: Rgb, size: f32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .child(icon(kind, px(size), hsla(color)))
}
