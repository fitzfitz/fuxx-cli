//! The settings the kit owns (Arch 3a): the app reads its settings file and hands the kit's part
//! over as one `KitPrefs`; `install` makes each a global the kit's views read. Must not: read the
//! settings file (the app does), or wake anything when nothing changed.

use fuxx_base::config::Entry;
use gpui::{App, Global};

use crate::components::cursor_prefs::CursorPrefs;
use crate::components::festive::Festive;
use crate::platform::reduce_motion::Motion;
use crate::platform::sounds::SoundPrefs;
use crate::theme::{ActiveTheme, Theme, set_theme};

/// Everything the kit reads from the settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KitPrefs {
    pub theme: Theme,
    pub festive: Festive,
    pub cursor: CursorPrefs,
    pub motion: Motion,
    pub sounds: SoundPrefs,
}

impl KitPrefs {
    /// `theme`, and every other kit setting at its default.
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            ..Self::default()
        }
    }

    /// The kit's keys read from the settings file's `entries` (each module reads its own), with
    /// `theme` as the app resolved it (`theme::resolve`, with the plugin themes it lists); a
    /// warning per value that can't be read.
    pub fn from_entries(entries: &[Entry], theme: Theme) -> (Self, Vec<String>) {
        let (festive, mut warnings) = Festive::from_entries(entries);
        let (cursor, w) = CursorPrefs::from_entries(entries);
        warnings.extend(w);
        let (motion, w) = Motion::from_entries(entries);
        warnings.extend(w);
        let (sounds, w) = SoundPrefs::from_entries(entries);
        warnings.extend(w);
        let kit = Self {
            theme,
            festive,
            cursor,
            motion,
            sounds,
        };
        (kit, warnings)
    }

    /// The kit's settings in use (each at its default until the app sets it).
    pub fn current(cx: &App) -> Self {
        Self {
            theme: *cx.theme(),
            festive: Festive::get(cx),
            cursor: CursorPrefs::get(cx),
            motion: Motion::get(cx),
            sounds: SoundPrefs::get(cx).clone(),
        }
    }

    /// Makes these the kit's globals: only what changed is set, and a change redraws every window.
    pub fn install(self, cx: &mut App) {
        set_theme(cx, self.theme);
        let festive = set_changed(cx, self.festive);
        let cursor = set_changed(cx, self.cursor);
        let motion = set_changed(cx, self.motion);
        let sounds = set_changed(cx, self.sounds);
        if festive || cursor || motion || sounds {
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
#[path = "settings_tests.rs"]
mod tests;
