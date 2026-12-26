//! Whether fuxx looks for its own updates (Arch 3d). Must not: ask anyone (`updater` does).

use fuxx_base::config::{Entry, switch_from_entries};
use fuxx_ui::settings::Setting;
use fuxx_ui::settings::row::SettingRow;
use gpui::Global;

/// Whether fuxx looks for a newer fuxx.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateSettings {
    /// `check-updates`: a bundled fuxx asks GitHub for a newer release at launch and once a day (default on). Fuxx →
    /// Check for Updates… works either way.
    pub check: bool,
}

impl Global for UpdateSettings {}

impl Setting for UpdateSettings {
    const KEYS: &'static [&'static str] = &["check-updates"];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (check, warnings) = switch_from_entries(entries, "check-updates", true);
        (Self { check }, warnings)
    }
}

pub const CHECK_UPDATES: SettingRow = SettingRow::switch(
    "check-updates",
    "Check for updates",
    "Asks GitHub once a day whether a newer fuxx is out.",
    |cx| UpdateSettings::get(cx).check,
);

#[cfg(test)]
#[path = "update_settings_tests.rs"]
mod tests;
