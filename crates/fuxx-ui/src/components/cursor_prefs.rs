//! The cursor settings the kit's carets read (Arch 3a): the shape drawn when no program has chosen
//! one (`cursor-style`) and whether it breathes instead of blinking (`cursor-glow`). The app parses
//! them and sets them through `KitPrefs`.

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
}
