//! The settings that say what is kept when you quit (Arch 3d): what reopens, and whether sessions go on without the
//! window. Must not: save or start a session.

use fuxx_base::config::{Entry, switch_from_entries};
use fuxx_ui::settings::Setting;
use fuxx_ui::settings::row::{Options, SettingRow};
use gpui::Global;

use crate::restore::RestoreMode;

/// What fuxx keeps between runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionSettings {
    /// `session-restore`: what reopens (see `RestoreMode`).
    pub restore: RestoreMode,
    /// `persistent-sessions`: sessions run in the background service and survive quitting (default off). Read at
    /// startup; changing it takes effect the next launch.
    pub persistent: bool,
}

impl Global for SessionSettings {}

impl Setting for SessionSettings {
    const KEYS: &'static [&'static str] = &["session-restore", "persistent-sessions"];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (restore, mut warnings) = RestoreMode::from_entries(entries);
        let (persistent, w) = switch_from_entries(entries, "persistent-sessions", false);
        warnings.extend(w);
        let read = Self {
            restore,
            persistent,
        };
        (read, warnings)
    }
}

pub const RESTORE: SettingRow = SettingRow::choice(
    "session-restore",
    "Restore sessions",
    "Reopen your workspaces, and the agents in them, next time.",
    &Options {
        all: &RestoreMode::ALL,
        label: RestoreMode::label,
        value: RestoreMode::as_str,
        now: |cx| SessionSettings::get(cx).restore,
        always_written: false,
    },
);

pub const KEEP_RUNNING: SettingRow = SettingRow::switch(
    "persistent-sessions",
    "Keep running after quit",
    "Takes effect the next time fuxx starts.",
    |cx| SessionSettings::get(cx).persistent,
)
.off_by_default();

#[cfg(test)]
#[path = "session_settings_tests.rs"]
mod tests;
