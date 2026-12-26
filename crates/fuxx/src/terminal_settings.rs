//! The settings terminals own (Arch 3d). Must not: draw. The cursor's are the kit's (`CursorPrefs`): the text box has
//! one too.

use fuxx_base::config::{Entry, switch_from_entries};
use fuxx_ui::settings::Setting;
use fuxx_ui::settings::row::SettingRow;
use gpui::Global;

/// How terminals show what ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalSettings {
    /// `command-blocks`: new terminals' zsh gets fuxx's integration, and the window draws command blocks
    /// (default on, M11l).
    pub command_blocks: bool,
    /// `shell-cards`: a zsh tab with fuxx's marks shows each finished command as a card (default on, M11ab).
    pub shell_cards: bool,
}

impl Global for TerminalSettings {}

impl Setting for TerminalSettings {
    const KEYS: &'static [&'static str] = &["command-blocks", "shell-cards"];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (command_blocks, mut warnings) = switch_from_entries(entries, "command-blocks", true);
        let (shell_cards, w) = switch_from_entries(entries, "shell-cards", true);
        warnings.extend(w);
        (
            Self {
                command_blocks,
                shell_cards,
            },
            warnings,
        )
    }
}

pub const COMMAND_BLOCKS: SettingRow = SettingRow::switch(
    "command-blocks",
    "Command blocks",
    "Marks each command in zsh. New terminals only.",
    |cx| TerminalSettings::get(cx).command_blocks,
);

/// Off, and can't be turned, while Command blocks is off: there are no marks to card.
pub const SHELL_CARDS: SettingRow = SettingRow::switch(
    "shell-cards",
    "Commands as cards",
    "Shows each finished command as a card. Needs Command blocks.",
    |cx| TerminalSettings::get(cx).shell_cards,
)
.needs(|cx| TerminalSettings::get(cx).command_blocks);

#[cfg(test)]
#[path = "terminal_settings_tests.rs"]
mod tests;
