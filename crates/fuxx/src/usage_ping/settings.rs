//! The usage ping's switch (Arch 3d). Must not: send anything.

use fuxx_base::config::{Entry, switch_from_entries};
use fuxx_ui::settings::Setting;
use gpui::Global;

/// Whether the anonymous daily ping goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsagePingSettings {
    /// `usage-ping`: a bundled fuxx sends its anonymous daily usage ping (M11bg; default on; nothing goes before
    /// you have seen the notice).
    pub on: bool,
}

impl Global for UsagePingSettings {}

impl Setting for UsagePingSettings {
    const KEYS: &'static [&'static str] = &["usage-ping"];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (on, warnings) = switch_from_entries(entries, "usage-ping", true);
        (Self { on }, warnings)
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
