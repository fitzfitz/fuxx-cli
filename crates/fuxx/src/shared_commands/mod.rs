//! The `/` commands fuxx runs itself, the same way in every agent tab (M11ay): which of them an agent is offered,
//! what a typed line names, and which of the agent's own commands they hide. Pure: the tab says what it knows
//! (`Abilities`) and runs the command. Owns: the shared list, its names and its about-lines.

use fuxx_agent::providers::{AgentCommand, CommandKind};

mod menu;
pub use menu::{SlashRow, command_text, slash_label, slash_rows};

/// One command fuxx runs itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shared {
    Model,
    Effort,
    Usage,
    Plan,
    Mode,
    New,
    Clear,
    Compact,
    /// The tab's handle: bare opens its rename box, with words it takes them (M11bf).
    Rename,
    /// Remote on or off for this tab (Flying fuxx, M11bh).
    FlyingFuxx,
}

impl Shared {
    /// Every shared command, in the menu's order.
    pub const ALL: [Shared; 10] = [
        Shared::Model,
        Shared::Effort,
        Shared::Usage,
        Shared::Plan,
        Shared::Mode,
        Shared::New,
        Shared::Clear,
        Shared::Compact,
        Shared::Rename,
        Shared::FlyingFuxx,
    ];

    /// Its name, without the slash.
    pub fn name(self) -> &'static str {
        match self {
            Shared::Model => "model",
            Shared::Effort => "effort",
            Shared::Usage => "usage",
            Shared::Plan => "plan",
            Shared::Mode => "mode",
            Shared::New => "new",
            Shared::Clear => "clear",
            Shared::Compact => "compact",
            Shared::Rename => "rename",
            Shared::FlyingFuxx => "flying-fuxx",
        }
    }

    /// Its line in the menu.
    pub fn about(self) -> &'static str {
        match self {
            Shared::Model => "Choose the model",
            Shared::Effort => "Choose reasoning effort",
            Shared::Usage => "View usage",
            Shared::Plan => "Switch to Plan mode",
            Shared::Mode => "Choose the mode",
            Shared::New => "Start a new conversation",
            Shared::Clear => "Clear the conversation and start fresh",
            Shared::Compact => "Compact the conversation",
            Shared::Rename => "Rename this tab",
            Shared::FlyingFuxx => "Reach this tab from Telegram",
        }
    }
}

/// The id every agent gives its Plan mode (M11ay Task 0).
pub const PLAN_MODE: &str = "plan";

/// What the tab knows about its agent. `None`: the agent's list is loading or failed — the command stays offered
/// (a `/model` typed in the first second opens the menu, as before M11ay).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Abilities {
    pub has_models: Option<bool>,
    pub has_efforts: Option<bool>,
    /// The mode list has `PLAN_MODE` and the tab isn't in it.
    pub plan_available: Option<bool>,
    /// Two or more modes.
    pub many_modes: Option<bool>,
    pub has_usage: bool,
    /// The tab has an agent: it can start a fresh conversation (`/new`, `/clear`), be renamed and reached.
    pub fresh: bool,
    pub compacts: bool,
    /// A sub-agent lane's box: only what acts on the tab, never on the conversation.
    pub in_lane: bool,
}

/// The shared commands this agent is offered, in the menu's order.
pub fn offered(ab: &Abilities) -> Vec<Shared> {
    let unless_known_no = |known: Option<bool>| known != Some(false);
    Shared::ALL
        .into_iter()
        .filter(|s| match s {
            Shared::Model => unless_known_no(ab.has_models),
            Shared::Effort => unless_known_no(ab.has_efforts),
            Shared::Usage => ab.has_usage,
            Shared::Plan => !ab.in_lane && unless_known_no(ab.plan_available),
            Shared::Mode => !ab.in_lane && unless_known_no(ab.many_modes),
            Shared::New | Shared::Clear => !ab.in_lane && ab.fresh,
            Shared::Compact => !ab.in_lane && ab.compacts,
            Shared::Rename => ab.fresh,
            Shared::FlyingFuxx => !ab.in_lane && ab.fresh,
        })
        .collect()
}

/// The shared command the whole typed line names (trimmed, no arguments), among `offered`.
pub fn bare(typed: &str, offered: &[Shared]) -> Option<Shared> {
    let name = typed.trim().strip_prefix('/')?;
    offered.iter().copied().find(|s| s.name() == name)
}

/// The shared command the typed line starts with, among `offered`, and the words after it: only `/rename` takes any
/// (every other command with words is the agent's).
pub fn with_words<'a>(typed: &'a str, offered: &[Shared]) -> Option<(Shared, &'a str)> {
    let (name, words) = (typed.trim().strip_prefix('/')?).split_once(char::is_whitespace)?;
    let takes = |s: &Shared| *s == Shared::Rename && s.name() == name;
    Some((offered.iter().copied().find(takes)?, words.trim_start()))
}

/// Whether the agent's own `cmd` is hidden by one of `offered`: a command (never a skill or a sub-agent) whose name
/// or an alias is a shared command's name.
pub fn hidden(cmd: &AgentCommand, offered: &[Shared]) -> bool {
    cmd.kind == CommandKind::Command
        && offered
            .iter()
            .any(|s| cmd.name == s.name() || cmd.aliases.iter().any(|a| a == s.name()))
}

/// How `/compact` reaches the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompactRoute {
    /// Its own request (`Action::Compact`).
    Action,
    /// `/compact` sent as a message (an agent whose own list has it).
    Text,
}

/// How `/compact` reaches an agent that compacts by request (`provider_compacts`) or lists its own `compact`
/// (`agent_lists_compact`); `None`: it can't, and `/compact` isn't offered.
pub fn compact_route(provider_compacts: bool, agent_lists_compact: bool) -> Option<CompactRoute> {
    if provider_compacts {
        Some(CompactRoute::Action)
    } else if agent_lists_compact {
        Some(CompactRoute::Text)
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
