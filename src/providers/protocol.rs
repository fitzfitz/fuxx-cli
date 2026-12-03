//! Which protocol an agent tab speaks (M11av): today's stream-json, or ACP. A tab's provider id says it — `claude`
//! or `claude+acp` — so the layout model and the restore file keep it with no field of their own, and an old file
//! reads as stream. The `agent-protocol.<agent>` settings pick it for new tabs. Owns: `Protocol`, the id helpers,
//! the settings reader. Must not: know any agent's details.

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
    /// Its settings word.
    pub fn as_str(self) -> &'static str {
        match self {
            Protocol::Stream => "stream",
            Protocol::Acp => "acp",
        }
    }

    /// `stream` or `acp`, trimmed, any case.
    pub fn parse(value: &str) -> Option<Protocol> {
        match value.trim().to_lowercase().as_str() {
            "stream" => Some(Protocol::Stream),
            "acp" => Some(Protocol::Acp),
            _ => None,
        }
    }
}

/// The ending an ACP tab's provider id carries.
const ACP_ID: &str = "+acp";
/// The settings key's start: `agent-protocol.<agent>`.
const KEY: &str = "agent-protocol.";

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

/// The agents set to ACP by `agent-protocol.<agent>` lines (the last line for an agent wins; an empty or bad value is
/// the default, stream), in the order first named, of the `known` ACP agents; and a warning for each bad value or
/// unknown agent.
pub fn acp_agents(entries: &[Entry], known: &[&str]) -> (Vec<String>, Vec<String>) {
    let mut set: Vec<(String, Protocol)> = Vec::new();
    let mut warnings = Vec::new();
    for entry in entries.iter().filter(|e| e.key.starts_with(KEY)) {
        let agent = &entry.key[KEY.len()..];
        if !known.contains(&agent) {
            let names = known.join(", ");
            warnings.push(format!(
                "{}: fuxx has no ACP agent called {agent} ({names})",
                entry.key
            ));
            continue;
        }
        // An empty value is the default; a bad one warns and counts as the default too.
        let protocol = match entry.value.trim() {
            "" => Protocol::Stream,
            value => Protocol::parse(value).unwrap_or_else(|| {
                warnings.push(format!(
                    "{} \"{}\": expected stream or acp",
                    entry.key, entry.value
                ));
                Protocol::Stream
            }),
        };
        match set.iter_mut().find(|(a, _)| a == agent) {
            Some(slot) => slot.1 = protocol,
            None => set.push((agent.to_string(), protocol)),
        }
    }
    let acp = set
        .into_iter()
        .filter(|(_, p)| *p == Protocol::Acp)
        .map(|(a, _)| a)
        .collect();
    (acp, warnings)
}
