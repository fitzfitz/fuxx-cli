//! The settings of the window itself (Arch 3d): its status bar, and asking before a tab closes. Must not: draw.

use fuxx_base::config::{Entry, switch_from_entries};
use fuxx_ui::settings::Setting;
use gpui::Global;

/// How the window works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowSettings {
    /// `status-bar`: the bar at the window's bottom (M11v part 3; default on).
    pub status_bar: bool,
    /// `confirm-close`: closing an agent or terminal tab asks first (the 2026-11-24 chores; default on).
    pub confirm_close: bool,
}

impl Global for WindowSettings {}

impl Setting for WindowSettings {
    const KEYS: &'static [&'static str] = &["status-bar", "confirm-close"];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (status_bar, mut warnings) = switch_from_entries(entries, "status-bar", true);
        let (confirm_close, w) = switch_from_entries(entries, "confirm-close", true);
        warnings.extend(w);
        (
            Self {
                status_bar,
                confirm_close,
            },
            warnings,
        )
    }
}

#[cfg(test)]
#[path = "window_settings_tests.rs"]
mod tests;
