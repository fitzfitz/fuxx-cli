use super::*;
use crate::terminal_settings::TerminalSettings;

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}

/// `shell_cards`, as read.
fn read_shell_cards(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = TerminalSettings::from_entries(entries);
    (read.shell_cards, warnings)
}

/// `command_blocks`, as read.
fn read_command_blocks(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = TerminalSettings::from_entries(entries);
    (read.command_blocks, warnings)
}

/// M11ab: `shell-cards = on | off`, on by default.
#[test]
fn shell_cards_setting() {
    assert_eq!(read_shell_cards(&[]), (true, vec![]));
    assert_eq!(
        read_shell_cards(&[entry("shell-cards", "off")]),
        (false, vec![])
    );
    assert_eq!(
        read_shell_cards(&[entry("shell-cards", "maybe")]),
        (
            true,
            vec!["shell-cards \"maybe\": expected on or off".to_string()]
        )
    );
}

#[test]
fn command_blocks_setting() {
    assert_eq!(read_command_blocks(&[]), (true, vec![]));
    assert_eq!(
        read_command_blocks(&[entry("command-blocks", "off")]),
        (false, vec![])
    );
    assert_eq!(
        read_command_blocks(&[entry("command-blocks", "maybe")]),
        (
            true,
            vec!["command-blocks \"maybe\": expected on or off".to_string()]
        )
    );
}
