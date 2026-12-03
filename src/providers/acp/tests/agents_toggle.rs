//! The one Agents toggle (chore after M11av): Terminal Agentic | ACP, the setting's reader and writer, and which new
//! tabs it makes ACP.

use super::*;

#[test]
fn protocol_choice_has_terminal_agentic_and_acp() {
    assert_eq!(Protocol::ALL, [Protocol::Stream, Protocol::Acp]);
    assert_eq!(
        Protocol::ALL.map(Protocol::label),
        ["Terminal Agentic", "ACP"]
    );
    assert_eq!(Protocol::ALL.map(Protocol::value), ["terminal", "acp"]);
}

#[test]
fn a_new_tab_is_acp_only_for_an_agent_with_an_acp_twin() {
    assert_eq!(
        protocol::new_tab_provider("claude", Protocol::Acp),
        "claude+acp"
    );
    assert_eq!(protocol::new_tab_provider("agy", Protocol::Acp), "agy+acp");
    assert_eq!(
        protocol::new_tab_provider("claude", Protocol::Stream),
        "claude"
    );
    assert_eq!(
        protocol::new_tab_provider("nobody", Protocol::Acp),
        "nobody"
    );
}

#[test]
fn agents_setting_defaults_to_terminal_and_old_lines_warn() {
    // One warning per old line, empty or not; the new key itself never warns.
    let entries = [
        entry("agent-protocol.claude", "acp"),
        entry("agent-protocol", "acp"),
        entry("agent-protocol.agy", ""),
    ];
    assert_eq!(
        protocol::from_entries(&entries).1,
        [
            "agent-protocol.claude is replaced by agent-protocol = acp | terminal",
            "agent-protocol.agy is replaced by agent-protocol = acp | terminal",
        ]
    );
    assert_eq!(protocol::from_entries(&[]), (Protocol::Stream, vec![]));
    assert_eq!(
        protocol::from_entries(&[entry("agent-protocol", "ACP")]),
        (Protocol::Acp, vec![])
    );
    assert_eq!(
        protocol::from_entries(&[entry("agent-protocol", "terminal")]).0,
        Protocol::Stream
    );
    // A v0.13.17 per-agent `= acp` line still means ACP while there's no `agent-protocol` line (it was released).
    assert_eq!(
        protocol::from_entries(&[
            entry("agent-protocol.claude", "acp"),
            entry("agent-protocol", "terminal")
        ])
        .0,
        Protocol::Stream
    );
    assert_eq!(
        protocol::from_entries(&[entry("agent-protocol.agy", "stream")]).0,
        Protocol::Stream
    );
    assert_eq!(
        protocol::from_entries(&[entry("agent-protocol.claude", "acp")]),
        (
            Protocol::Acp,
            vec![
                "agent-protocol.claude is replaced by agent-protocol = acp | terminal".to_string()
            ]
        )
    );
    assert_eq!(
        protocol::from_entries(&[entry("agent-protocol", "json")]).1,
        ["agent-protocol \"json\": expected terminal or acp"]
    );
}

/// Terminal Agentic is written out, not left as no line: an old v0.13.17 `= acp` line would otherwise win.
#[test]
fn agent_protocol_values_write_the_choice() {
    assert_eq!(
        crate::prefs::agent_protocol_values(Protocol::Stream),
        ["terminal"]
    );
    assert_eq!(crate::prefs::agent_protocol_values(Protocol::Acp), ["acp"]);
}
