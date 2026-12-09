//! Which protocol an agent tab speaks (M11av): Terminal Agentic (the agent's own stream-json), or ACP — called
//! **Native** everywhere a user sees or types it (M11ax: "ACP" stays in code). A tab's provider id says it — `claude`
//! or `claude+native` (an old `claude+acp` still reads) — so the layout model and the restore file keep it with no
//! field of their own, and an old file reads as Terminal Agentic. The one `agent-protocol = terminal | native` setting
//! (an old `acp` still reads) picks it for new tabs. Owns: `Protocol`, the id helpers, the settings reader. Must not:
//! know any agent's details.

use fuxx_base::config::{Entry, choice_from_entries};

/// How fuxx talks to an agent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Protocol {
    /// The agent's own machine-readable mode (stream-json), through its translator.
    #[default]
    Stream,
    /// The Agent Client Protocol, through `fuxx_acp`.
    Acp,
}

impl Protocol {
    /// Every choice, in the order Preferences shows them.
    pub const ALL: [Protocol; 2] = [Protocol::Stream, Protocol::Acp];

    /// Its name in Preferences.
    pub fn label(self) -> &'static str {
        match self {
            Protocol::Stream => "Terminal Agentic",
            Protocol::Acp => "Native",
        }
    }

    /// Its settings word, also the scripting API's `protocol`.
    pub fn value(self) -> &'static str {
        match self {
            Protocol::Stream => "terminal",
            Protocol::Acp => "native",
        }
    }
}

/// The ending an ACP tab's provider id carries.
const ACP_ID: &str = "+native";
/// The ending ids had before M11ax (restore files, layouts, scripts): still read.
const OLD_ACP_ID: &str = "+acp";
/// The settings word before M11ax: still read as `native`, silently.
const OLD_ACP_WORD: &str = "acp";
/// The start of the old per-agent keys, `agent-protocol.<agent>` (v0.13.17; replaced by one setting).
const OLD_KEY: &str = "agent-protocol.";

/// The provider id of a tab of `agent` speaking `protocol`.
pub fn tab_provider(agent: &str, protocol: Protocol) -> String {
    match protocol {
        Protocol::Stream => agent.to_string(),
        Protocol::Acp => format!("{agent}{ACP_ID}"),
    }
}

/// A tab's provider id as the agent and its protocol.
pub fn split(id: &str) -> (&str, Protocol) {
    match id
        .strip_suffix(ACP_ID)
        .or_else(|| id.strip_suffix(OLD_ACP_ID))
    {
        Some(agent) => (agent, Protocol::Acp),
        None => (id, Protocol::Stream),
    }
}

/// The provider id of a new tab of `agent` when the setting is `chosen`: ACP for an agent with an ACP twin, and
/// always for one fuxx runs only that way (Codex, opencode, Gemini, an added agent).
pub fn new_tab_provider(agent: &str, chosen: Protocol) -> String {
    match chosen {
        _ if super::acp::native_only(agent) => tab_provider(agent, Protocol::Acp),
        Protocol::Acp if super::acp::by_name(agent).is_some() => tab_provider(agent, Protocol::Acp),
        _ => agent.to_string(),
    }
}

/// One warning for each old `agent-protocol.<agent>` line, which is read for nothing.
fn old_per_agent_lines(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .filter(|e| e.key.starts_with(OLD_KEY))
        .map(|e| {
            format!(
                "{} is replaced by agent-protocol = native | terminal",
                e.key
            )
        })
        .collect()
}

/// Whether an old per-agent line says `acp` (the last line for each agent counts), so a v0.13.17 choice of ACP
/// carries over while there's no `agent-protocol` line.
fn old_lines_say_acp(entries: &[Entry]) -> bool {
    let mut last: Vec<(&str, bool)> = Vec::new();
    for e in entries.iter().filter(|e| e.key.starts_with(OLD_KEY)) {
        let acp = says_native(&e.value);
        match last.iter_mut().find(|(k, _)| *k == e.key) {
            Some(slot) => slot.1 = acp,
            None => last.push((&e.key, acp)),
        }
    }
    last.iter().any(|&(_, acp)| acp)
}

/// Whether a settings value names the ACP side: `native`, or the old `acp`.
fn says_native(value: &str) -> bool {
    let v = value.trim();
    v.eq_ignore_ascii_case(Protocol::Acp.value()) || v.eq_ignore_ascii_case(OLD_ACP_WORD)
}

/// `agent-protocol`, Terminal Agentic by default (see `choice_from_entries`). With no `agent-protocol` line, a
/// v0.13.17 `agent-protocol.<agent> = acp` line still means ACP; every old line warns.
pub fn from_entries(entries: &[Entry]) -> (Protocol, Vec<String>) {
    // The old word reads as the new one, so it neither warns nor is named in a warning.
    let renamed: Vec<Entry> = entries
        .iter()
        .map(|e| Entry {
            key: e.key.clone(),
            value: if e.key == "agent-protocol" && says_native(&e.value) {
                Protocol::Acp.value().to_string()
            } else {
                e.value.clone()
            },
        })
        .collect();
    let (chosen, mut warnings) = choice_from_entries(
        &renamed,
        "agent-protocol",
        Protocol::Stream,
        &Protocol::ALL,
        Protocol::value,
    );
    warnings.extend(old_per_agent_lines(entries));
    let set = entries.iter().any(|e| e.key == "agent-protocol");
    if !set && old_lines_say_acp(entries) {
        return (Protocol::Acp, warnings);
    }
    (chosen, warnings)
}
