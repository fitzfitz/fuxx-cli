//! Resolve `alacritty_terminal` cell colors to concrete RGB.
//!
//! `Term::colors()` only holds colors a program overrode (OSC 4/10/11/12) and is otherwise all
//! `None`, so we supply the palette ourselves, from the `TermColors`. Pure, no GPUI types.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, Rgb};

use crate::term_colors::TermColors;

/// Alacritty dims colors to 66% brightness.
const DIM_FACTOR: f32 = 0.66;

pub fn dim(c: Rgb) -> Rgb {
    let f = |v: u8| (v as f32 * DIM_FACTOR) as u8;
    Rgb {
        r: f(c.r),
        g: f(c.g),
        b: f(c.b),
    }
}

/// The xterm 256-color table: the theme's 16 palette colors, a 6x6x6 cube, then a 24-step gray ramp.
pub fn indexed_rgb(i: u8, theme: &TermColors) -> Rgb {
    match i {
        0..=15 => theme.palette[i as usize],
        16..=231 => {
            let i = i - 16;
            let (r, g, b) = (i / 36, (i % 36) / 6, i % 6);
            let step = |v: u8| if v == 0 { 0 } else { v * 40 + 55 };
            Rgb {
                r: step(r),
                g: step(g),
                b: step(b),
            }
        }
        232..=255 => {
            let v = (i - 232) * 10 + 8;
            Rgb { r: v, g: v, b: v }
        }
    }
}

/// Default for any index in alacritty's 269-slot color table
/// (0-255 indexed, 256 fg, 257 bg, 258 cursor, 259-266 dim 0-7, 267 bright fg, 268 dim fg).
pub fn default_for_index(idx: usize, theme: &TermColors) -> Rgb {
    match idx {
        0..=255 => indexed_rgb(idx as u8, theme),
        256 | 267 => theme.foreground,
        257 => theme.background,
        258 => theme.cursor.unwrap_or(theme.foreground),
        259..=266 => dim(theme.palette[idx - 259]),
        268 => dim(theme.foreground),
        _ => theme.foreground,
    }
}

/// A program's override wins; otherwise our palette.
pub fn resolve_index(idx: usize, overrides: &Colors, theme: &TermColors) -> Rgb {
    overrides[idx].unwrap_or_else(|| default_for_index(idx, theme))
}

pub fn resolve(color: Color, overrides: &Colors, theme: &TermColors) -> Rgb {
    match color {
        Color::Spec(rgb) => rgb,
        Color::Indexed(i) => resolve_index(i as usize, overrides, theme),
        Color::Named(n) => resolve_index(n as usize, overrides, theme),
    }
}

#[cfg(test)]
#[path = "colors_tests.rs"]
mod tests;
