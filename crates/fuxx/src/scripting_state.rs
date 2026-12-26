//! What scripting keeps for the window (Arch 3d): its switch. Must not: run a request (`workspace_api` does).

use fuxx_base::config::{Entry, switch_from_entries};
use fuxx_ui::settings::Setting;
use gpui::Global;

/// Whether scripts can talk to fuxx.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptingSettings {
    /// `scripting`: whether the scripting socket starts (default on).
    pub on: bool,
}

impl Global for ScriptingSettings {}

impl Setting for ScriptingSettings {
    const KEYS: &'static [&'static str] = &["scripting"];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (on, warnings) = switch_from_entries(entries, "scripting", true);
        (Self { on }, warnings)
    }
}

#[cfg(test)]
#[path = "scripting_state_tests.rs"]
mod tests;
