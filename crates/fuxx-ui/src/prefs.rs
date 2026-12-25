//! The settings the kit owns (Arch 3a): the app reads its settings file and hands the kit's part
//! over as one `KitPrefs`; `install` makes each a global the kit's views read. Must not: read the
//! settings file (the app does), or wake anything when nothing changed.

use gpui::{App, Global};

use crate::components::cursor_prefs::CursorPrefs;
use crate::components::festive::Festive;
use crate::theme::{ActiveTheme, Theme, set_theme};

/// Everything the kit reads from the settings, as the app parsed it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KitPrefs {
    pub theme: Theme,
    pub festive: Festive,
    pub cursor: CursorPrefs,
}

impl KitPrefs {
    /// `theme`, and every other kit setting at its default.
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            ..Self::default()
        }
    }

    /// The kit's settings in use (each at its default until the app sets it).
    pub fn current(cx: &App) -> Self {
        Self {
            theme: *cx.theme(),
            festive: Festive::get(cx),
            cursor: CursorPrefs::get(cx),
        }
    }

    /// Makes these the kit's globals: only what changed is set, and a change redraws every window.
    pub fn install(self, cx: &mut App) {
        set_theme(cx, self.theme);
        let festive = set_changed(cx, self.festive);
        let cursor = set_changed(cx, self.cursor);
        if festive || cursor {
            cx.refresh_windows();
        }
    }
}

/// Sets `value` as its global unless it is that already; whether it was set.
fn set_changed<G: Global + PartialEq>(cx: &mut App, value: G) -> bool {
    if cx.try_global::<G>() == Some(&value) {
        return false;
    }
    cx.set_global(value);
    true
}

#[cfg(test)]
#[path = "prefs_tests.rs"]
mod tests;
