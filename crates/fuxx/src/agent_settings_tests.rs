use super::*;
use crate::agent_settings::AgentSettings;

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}

/// `sessions_keep`, as read.
fn read_sessions_keep(entries: &[Entry]) -> (Keep, Vec<String>) {
    let (read, warnings) = AgentSettings::from_entries(entries);
    (read.sessions_keep, warnings)
}

/// `suggestions`, as read.
fn read_suggestions(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = AgentSettings::from_entries(entries);
    (read.suggestions, warnings)
}

/// `updates`, as read.
fn read_updates(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = AgentSettings::from_entries(entries);
    (read.updates, warnings)
}

/// Prompt suggestions (a chore after M11ar): on unless turned off.
/// The temp-files chore: closed tabs' temp files go after 7 days unless set otherwise.
#[test]
fn agent_sessions_keep_reads_and_defaults() {
    let keep = |v: &str| read_sessions_keep(&[entry("agent-sessions-keep", v)]);
    assert_eq!(read_sessions_keep(&[]), (Keep::Off, vec![]));
    assert_eq!(keep("30d").0, Keep::Day30);
    assert_eq!(keep("90d").0, Keep::Day90);
    assert_eq!(
        keep("7d"),
        (
            Keep::Off,
            vec!["agent-sessions-keep \"7d\": expected off, 30d or 90d".to_string()]
        )
    );
}

#[test]
fn agent_suggestions_setting_defaults_on() {
    let sug = |v: &str| entry("agent-suggestions", v);
    assert_eq!(read_suggestions(&[]), (true, vec![]));
    assert_eq!(read_suggestions(&[sug("off")]), (false, vec![]));
    assert_eq!(read_suggestions(&[sug("on")]), (true, vec![]));
}

#[test]
fn agent_updates_setting_defaults_on() {
    assert_eq!(read_updates(&[]), (true, vec![]));
    let off = entry("agent-updates", "off");
    assert_eq!(read_updates(&[off]), (false, vec![]));
    let (on, warnings) = read_updates(&[entry("agent-updates", "weekly")]);
    assert!(on && warnings.len() == 1);
}
