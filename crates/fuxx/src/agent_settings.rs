//! The settings agent tabs own (Arch 3d): how they talk to their agent, what they show, how agents and their sessions
//! are kept, and the presets. Must not: draw, or name a provider (each says its own facts).

use fuxx_agent::presets::{self, Preset};
use fuxx_agent::providers::{Protocol, acp, protocol};
use fuxx_base::config::{Entry, choice_from_entries, switch_from_entries};
use fuxx_ui::settings::Setting;
use gpui::{App, Global};

use crate::agent_sessions::Keep;

/// How agent tabs work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentSettings {
    /// `agent-sweep`: a light runs once round the agent box when its tab is shown (2026-11-22; default on).
    pub sweep: bool,
    /// `agent-suggestions`: Claude guesses your next message after a turn, shown as faint text in the empty box (a
    /// chore after M11ar; default on). Read when an agent starts.
    pub suggestions: bool,
    /// `agent-protocol`: how new agent tabs talk to their agent (M11av); Terminal Agentic by default.
    pub protocol: Protocol,
    /// `agent-updates`: whether fuxx updates your agents by itself (M11bk; default on).
    pub updates: bool,
    /// `agent-sessions-keep`: how long fuxx's agent sessions stay unused (M11az; default off).
    pub sessions_keep: Keep,
}

impl Global for AgentSettings {}

impl Setting for AgentSettings {
    const KEYS: &'static [&'static str] = &[
        "agent-sweep",
        "agent-suggestions",
        "agent-protocol",
        "agent-protocol.",
        "agent-updates",
        "agent-sessions-keep",
    ];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (sweep, mut warnings) = switch_from_entries(entries, "agent-sweep", true);
        let (suggestions, w) = switch_from_entries(entries, "agent-suggestions", true);
        warnings.extend(w);
        let (protocol, w) = protocol::from_entries(entries);
        warnings.extend(w);
        let (updates, w) = switch_from_entries(entries, "agent-updates", true);
        warnings.extend(w);
        let (sessions_keep, w) = choice_from_entries(
            entries,
            "agent-sessions-keep",
            Keep::default(),
            &Keep::ALL,
            Keep::value,
        );
        warnings.extend(w);
        let read = Self {
            sweep,
            suggestions,
            protocol,
            updates,
            sessions_keep,
        };
        (read, warnings)
    }
}

/// The agent presets: fuxx's own, and yours.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PresetSettings {
    /// The built-ins, then the `agent-preset` and `custom-agent` lines.
    pub presets: Vec<Preset>,
    /// The agents your `custom-agent` lines add (M11ax), each with its command's words.
    added: Vec<(String, Vec<String>)>,
}

impl Global for PresetSettings {}

impl Setting for PresetSettings {
    const KEYS: &'static [&'static str] = &["agent-preset", "custom-agent"];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (presets, warnings) = presets::from_entries(entries);
        // `presets::from_entries` has warned about these already.
        let (added, _) = presets::custom_agents(entries);
        (Self { presets, added }, warnings)
    }

    /// The agents' own code hears of the added ones.
    fn applied(&self, _cx: &mut App) {
        acp::set_added(&self.added);
    }
}

#[cfg(test)]
#[path = "agent_settings_tests.rs"]
mod tests;
