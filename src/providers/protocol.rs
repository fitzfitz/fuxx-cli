//! Which protocol an agent tab speaks (M11av): Terminal Agentic (the agent's own stream-json), or ACP. A tab's
//! provider id says it — `claude` or `claude+acp` — so the layout model and the restore file keep it with no field of
//! their own, and an old file reads as Terminal Agentic. The one `agent-protocol = terminal | acp` setting picks it
//! for new tabs. Owns: `Protocol`, the id helpers, the old-line warnings. Must not: know any agent's details.

use crate::settings::Entry;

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
            Protocol::Acp => "ACP",
        }
    }

    /// Its settings word, also the scripting API's `protocol`.
    pub fn value(self) -> &'static str {
        match self {
            Protocol::Stream => "terminal",
            Protocol::Acp => "acp",
        }
    }
}

/// The ending an ACP tab's provider id carries.
const ACP_ID: &str = "+acp";
/// The start of the old per-agent keys, `agent-protocol.<agent>` (never released; replaced by one setting).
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
    match id.strip_suffix(ACP_ID) {
        Some(agent) => (agent, Protocol::Acp),
        None => (id, Protocol::Stream),
    }
}

/// The provider id of a new tab of `agent` when the setting is `chosen`: ACP only for an agent with an ACP twin.
pub fn new_tab_provider(agent: &str, chosen: Protocol) -> String {
    match chosen {
        Protocol::Acp if super::acp::by_name(agent).is_some() => tab_provider(agent, Protocol::Acp),
        _ => agent.to_string(),
    }
}

/// One warning for each old `agent-protocol.<agent>` line, which is read for nothing.
pub fn old_per_agent_lines(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .filter(|e| e.key.starts_with(OLD_KEY))
        .map(|e| format!("{} is replaced by agent-protocol = acp | terminal", e.key))
        .collect()
}
