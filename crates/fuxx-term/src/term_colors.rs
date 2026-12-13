//! The colours the terminal engine draws with (Arch 2b): a theme's terminal colours, without
//! its window chrome, so the engine needs no `Theme`. `Theme::term_colors` makes one.

use std::cell::Cell;

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_text::color::{TEXT_MIN, contrast};

/// An `Rgb` from `0xrrggbb`.
pub const fn hex(v: u32) -> Rgb {
    Rgb {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    }
}

pub const DEFAULT_BACKGROUND: Rgb = hex(0x282c34);
pub const DEFAULT_FOREGROUND: Rgb = hex(0xffffff);
pub const DEFAULT_PALETTE: [Rgb; 16] = [
    hex(0x1d1f21),
    hex(0xcc6666),
    hex(0xb5bd68),
    hex(0xf0c674),
    hex(0x81a2be),
    hex(0xb294bb),
    hex(0x8abeb7),
    hex(0xc5c8c6),
    hex(0x666666),
    hex(0xd54e53),
    hex(0xb9ca4a),
    hex(0xe7c547),
    hex(0x7aa6da),
    hex(0xc397d8),
    hex(0x70c0b1),
    hex(0xeaeaea),
];

/// The fields of `Theme` the terminal reads (same names and types), plus the chrome's text
/// colour a selected glyph takes where its own doesn't read on the selection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TermColors {
    pub foreground: Rgb,
    pub background: Rgb,
    pub palette: [Rgb; 16],
    pub cursor: Option<Rgb>,
    pub cursor_text: Option<Rgb>,
    pub selection_background: Option<Rgb>,
    pub selection_foreground: Option<Rgb>,
    /// The chrome's text (`Theme::ui().text`); read only with a `selection_background` set.
    pub selection_text: Rgb,
}

impl Default for TermColors {
    /// The default theme's terminal colours. It sets no selection colour, so `selection_text`
    /// is never read; it holds the foreground.
    fn default() -> Self {
        TermColors {
            foreground: DEFAULT_FOREGROUND,
            background: DEFAULT_BACKGROUND,
            palette: DEFAULT_PALETTE,
            cursor: None,
            cursor_text: None,
            selection_background: None,
            selection_foreground: None,
            selection_text: DEFAULT_FOREGROUND,
        }
    }
}

/// `#rrggbb` or `rrggbb`, any case. Everything else (names, 3-digit hex) is `None`.
pub fn parse_color(s: &str) -> Option<Rgb> {
    let s = s.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(s, 16).ok().map(hex)
}

thread_local! {
    /// The last colours `selected_ink` saw, and their 16 palette colours and foreground as drawn
    /// selected (made once per theme, not per frame).
    static SELECTED_INK: Cell<Option<(TermColors, [Rgb; 17])>> = const { Cell::new(None) };
}

/// The colour a selected glyph of colour `fg` is drawn in on `colors`' selection: its own where
/// it reads there (`TEXT_MIN`), else the chrome's text. The palette and the foreground are
/// looked up from a table made once per theme; any other colour (true colour) is worked out.
pub fn selected_ink(colors: &TermColors, fg: Rgb) -> Rgb {
    let Some(bg) = colors.selection_background else {
        return fg;
    };
    let pick = |c: Rgb, text: Rgb| if contrast(c, bg) >= TEXT_MIN { c } else { text };
    let table = SELECTED_INK.with(|cache| match cache.get() {
        Some((t, table)) if t == *colors => table,
        _ => {
            let text = colors.selection_text;
            let mut table = [text; 17];
            for (slot, &c) in table.iter_mut().zip(colors.palette.iter()) {
                *slot = pick(c, text);
            }
            table[16] = pick(colors.foreground, text);
            cache.set(Some((*colors, table)));
            table
        }
    });
    let known = colors.palette.iter().chain([&colors.foreground]);
    match known.zip(table).find(|(c, _)| **c == fg) {
        Some((_, ink)) => ink,
        None => pick(fg, colors.selection_text),
    }
}
