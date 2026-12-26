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

/// The number of the page's option for `protocol`.
fn option(protocol: Protocol) -> usize {
    Protocol::ALL.iter().position(|&p| p == protocol).unwrap()
}

/// Terminal Agentic is written out, not left as no line: an old v0.13.17 `= acp` line would otherwise win.
#[test]
fn agent_protocol_values_write_the_choice() {
    let written = Protocol::ALL.map(|p| (p, PROTOCOL.lines(option(p))));
    assert!(written.contains(&(Protocol::Stream, vec!["terminal".to_string()])));
    assert!(written.contains(&(Protocol::Acp, vec!["native".to_string()])));
}

/// The words a user can see or type for the toggle, its warnings and the client's errors never say "acp" (your
/// rule, 2026-12-04: it stays in code). Package names and agy's own `agy acp --login` are the agents' words, not ours.
#[test]
fn no_user_text_says_acp() {
    let mut texts: Vec<String> = Vec::new();
    for p in Protocol::ALL {
        texts.push(p.label().to_string());
        texts.push(p.value().to_string());
        texts.push(protocol::tab_provider("claude", p));
    }
    for given in ["acp", "json", ""] {
        texts.extend(protocol::from_entries(&[entry("agent-protocol.claude", given)]).1);
        texts.extend(protocol::from_entries(&[entry("agent-protocol", given)]).1);
    }
    texts.push(fuxx_acp::AcpError::Version(2).to_string());
    texts.push(fuxx_acp::RESUME_NOTICE.to_string());
    texts.extend(PROTOCOL.lines(option(Protocol::Acp)));
    for text in [
        PROTOCOL.key,
        PROTOCOL.label,
        PROTOCOL.explanation,
        PROTOCOL.palette_name,
    ] {
        texts.push(text.to_string());
    }
    texts.extend(PROTOCOL.words.iter().map(|w| w.to_string()));
    for t in &texts {
        assert!(
            !t.to_lowercase().contains("acp"),
            "user text says acp: {t:?}"
        );
    }
}
