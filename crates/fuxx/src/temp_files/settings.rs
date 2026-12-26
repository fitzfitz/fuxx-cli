//! How long closed tabs' temp folders stay (Arch 3d). Must not: delete anything.

use fuxx_base::config::{Entry, choice_from_entries};
use fuxx_ui::settings::Setting;
use gpui::Global;

use super::Keep;

/// `temp-files-keep = off|1d|7d|30d` (the temp-files chore; default 7d).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TempFilesSettings {
    pub keep: Keep,
}

impl Global for TempFilesSettings {}

impl Setting for TempFilesSettings {
    const KEYS: &'static [&'static str] = &["temp-files-keep"];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (keep, warnings) = choice_from_entries(
            entries,
            "temp-files-keep",
            Keep::default(),
            &Keep::ALL,
            Keep::value,
        );
        (Self { keep }, warnings)
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
