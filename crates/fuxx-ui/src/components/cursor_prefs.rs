//! The cursor settings (Arch 3a, 3d): the shape drawn when no program has chosen one, whether it breathes, how it
//! moves, its colour and its fun. Here because the kit's carets, the terminal and the text box all read them. Must
//! not: draw a cursor.

use fuxx_base::config::{Entry, choice_from_entries, switch_from_entries};
use gpui::{App, Global};

pub use super::cursor_choices::{CursorFun, CursorShapeSetting};

/// The cursor settings in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorPrefs {
    pub shape: CursorShapeSetting,
    /// The caret breathes (on, the default) or blinks.
    pub glow: bool,
    /// The cursor slides to where it goes (on, the default) or jumps.
    pub glide: bool,
    /// `cursor-color = status|theme`: the cursor takes its terminal's status colour (`status`, the default, true) or
    /// always the theme's cursor colour (`theme`, false).
    pub follows_status: bool,
    /// An effect as you type (off by default).
    pub fun: CursorFun,
}

impl Default for CursorPrefs {
    fn default() -> Self {
        Self {
            shape: CursorShapeSetting::default(),
            glow: true,
            glide: true,
            follows_status: true,
            fun: CursorFun::default(),
        }
    }
}

impl Global for CursorPrefs {}

impl CursorPrefs {
    /// The settings as set (the defaults until the app sets them).
    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }
}

impl crate::settings::Setting for CursorPrefs {
    const KEYS: &'static [&'static str] = &[
        "cursor-style",
        "cursor-glow",
        "cursor-glide",
        "cursor-color",
        "cursor-fun",
    ];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (shape, mut warnings) = choice_from_entries(
            entries,
            "cursor-style",
            CursorShapeSetting::default(),
            &CursorShapeSetting::ALL,
            CursorShapeSetting::value,
        );
        let (glow, w) = switch_from_entries(entries, "cursor-glow", true);
        warnings.extend(w);
        let (glide, w) = switch_from_entries(entries, "cursor-glide", true);
        warnings.extend(w);
        let (follows_status, w) = choice_from_entries(
            entries,
            "cursor-color",
            true,
            &[true, false],
            follows_status_value,
        );
        warnings.extend(w);
        let (fun, w) = choice_from_entries(
            entries,
            "cursor-fun",
            CursorFun::default(),
            &CursorFun::ALL,
            CursorFun::value,
        );
        warnings.extend(w);
        let read = Self {
            shape,
            glow,
            glide,
            follows_status,
            fun,
        };
        (read, warnings)
    }
}

/// `cursor-color` as written in the settings file.
pub fn follows_status_value(follows: bool) -> &'static str {
    if follows { "status" } else { "theme" }
}
