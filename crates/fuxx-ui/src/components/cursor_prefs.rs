//! The cursor settings the kit's carets read (Arch 3a): the shape drawn when no program has chosen
//! one (`cursor-style`) and whether it breathes instead of blinking (`cursor-glow`). The app parses
//! them and sets them through `KitPrefs`.

use fuxx_base::config::{Entry, choice_from_entries, switch_from_entries};
use gpui::{App, Global};

/// The `cursor-style` setting: the shape fuxx draws when no program has chosen one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CursorShapeSetting {
    #[default]
    Bar,
    Underline,
    Hollow,
    Block,
}

impl CursorShapeSetting {
    /// In Preferences' order.
    pub const ALL: [CursorShapeSetting; 4] = [
        CursorShapeSetting::Bar,
        CursorShapeSetting::Underline,
        CursorShapeSetting::Hollow,
        CursorShapeSetting::Block,
    ];

    /// As written in the settings file.
    pub fn value(self) -> &'static str {
        match self {
            CursorShapeSetting::Bar => "bar",
            CursorShapeSetting::Underline => "underline",
            CursorShapeSetting::Hollow => "hollow",
            CursorShapeSetting::Block => "block",
        }
    }

    /// As Preferences shows it.
    pub fn label(self) -> &'static str {
        match self {
            CursorShapeSetting::Bar => "Bar",
            CursorShapeSetting::Underline => "Underline",
            CursorShapeSetting::Hollow => "Hollow",
            CursorShapeSetting::Block => "Block",
        }
    }
}

/// The cursor settings in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorPrefs {
    pub shape: CursorShapeSetting,
    /// The caret breathes (on, the default) or blinks.
    pub glow: bool,
}

impl Default for CursorPrefs {
    fn default() -> Self {
        Self {
            shape: CursorShapeSetting::default(),
            glow: true,
        }
    }
}

impl Global for CursorPrefs {}

impl CursorPrefs {
    /// The settings as set (the defaults until the app sets them).
    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }

    /// The `cursor-style` lines (bar by default; see `choice_from_entries`) and the `cursor-glow`
    /// ones (on by default; see `switch_from_entries`).
    pub fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (shape, mut warnings) = choice_from_entries(
            entries,
            "cursor-style",
            CursorShapeSetting::default(),
            &CursorShapeSetting::ALL,
            CursorShapeSetting::value,
        );
        let (glow, glow_warnings) = switch_from_entries(entries, "cursor-glow", true);
        warnings.extend(glow_warnings);
        (Self { shape, glow }, warnings)
    }
}
