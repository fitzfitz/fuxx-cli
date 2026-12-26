//! The settings file tabs own (Arch 3d). Must not: draw.

use fuxx_base::config::{Entry, switch_from_entries};
use fuxx_ui::settings::Setting;
use gpui::Global;

/// How file tabs show a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileSettings {
    /// `file-wrap`: long lines wrap at the tab's width (default off, M11x).
    pub wrap: bool,
}

impl Global for FileSettings {}

impl Setting for FileSettings {
    const KEYS: &'static [&'static str] = &["file-wrap"];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (wrap, warnings) = switch_from_entries(entries, "file-wrap", false);
        (Self { wrap }, warnings)
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
