//! A theme colour as GPUI paints it (moved from `terminal_view` in Arch 3a). Must not: hold state.

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{Hsla, Rgba};

/// `c`, opaque, as GPUI's colour.
pub fn hsla(c: Rgb) -> Hsla {
    Rgba {
        r: c.r as f32 / 255.0,
        g: c.g as f32 / 255.0,
        b: c.b as f32 / 255.0,
        a: 1.0,
    }
    .into()
}
