//! The `/` list's rows (M11ay): fuxx's own commands first, then the agent's commands, skills and sub-agents, each
//! section under its heading; an agent command a shared one hides is left out. Pure.

use super::{Shared, hidden};
use fuxx_agent::providers::{AgentCommand, CommandKind, Provider};
use fuxx_text::fuzzy::fuzzy;

/// The `/` list's section headings.
pub const SLASH_HEADINGS: [&str; 4] = ["fuxx", "Commands", "Skills", "Agents"];

/// A section of the `/` list: fuxx's own commands (M11ay), or one kind of the agent's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlashSection {
    Fuxx,
    Kind(CommandKind),
}

impl SlashSection {
    /// Its heading (`SLASH_HEADINGS`).
    pub fn heading(self) -> &'static str {
        SLASH_HEADINGS[match self {
            SlashSection::Fuxx => 0,
            SlashSection::Kind(CommandKind::Command) => 1,
            SlashSection::Kind(CommandKind::Skill) => 2,
            SlashSection::Kind(CommandKind::Agent) => 3,
        }]
    }
}

/// A row of the `/` list: a section's heading, a command fuxx runs itself, or one of the agent's
/// (its place in the catalog's list); each with the chars of its name the query matched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlashRow {
    Heading(SlashSection),
    Shared {
        which: Shared,
        positions: Vec<usize>,
    },
    Item {
        ix: usize,
        positions: Vec<usize>,
    },
}

/// How the agent's command `cmd` is written in the box: a skill in the agent's own form (M11ay), else `/name`.
pub fn command_text(cmd: &AgentCommand, provider: &dyn Provider) -> String {
    match cmd.kind {
        CommandKind::Skill => provider.skill_text(&cmd.name),
        _ => format!("/{}", cmd.name),
    }
}

/// A row's name as the `/` list shows it: what picking it inserts (`/model`, Codex's `$tidy`); a heading has none.
pub fn slash_label(
    row: &SlashRow,
    commands: &[AgentCommand],
    provider: &dyn Provider,
) -> Option<String> {
    match row {
        SlashRow::Heading(_) => None,
        SlashRow::Shared { which, .. } => Some(format!("/{}", which.name())),
        SlashRow::Item { ix, .. } => Some(command_text(commands.get(*ix)?, provider)),
    }
}

/// The `/` list for `query`: first the `shared` commands that match it (all of them, best first),
/// then the agent's commands, skills and sub-agents (fuzzy, on the name and the aliases), best
/// first, at most `limit` of each, each group under its heading. An agent command a shared one
/// hides is left out.
pub fn slash_rows(
    shared: &[Shared],
    commands: &[AgentCommand],
    query: &str,
    limit: usize,
) -> Vec<SlashRow> {
    let mut rows = Vec::new();
    let mut ours: Vec<(i32, Shared, Vec<usize>)> = shared
        .iter()
        .filter_map(|s| fuzzy(query, s.name()).map(|m| (m.score, *s, m.positions)))
        .collect();
    ours.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    if !ours.is_empty() {
        rows.push(SlashRow::Heading(SlashSection::Fuxx));
        rows.extend(
            ours.into_iter()
                .map(|(_, which, positions)| SlashRow::Shared { which, positions }),
        );
    }
    for kind in [CommandKind::Command, CommandKind::Skill, CommandKind::Agent] {
        // (score, place, the name's matched chars) of each command of this kind that matches.
        let mut found: Vec<(i32, usize, Vec<usize>)> = commands
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == kind && !hidden(c, shared))
            .filter_map(|(ix, c)| {
                if let Some(m) = fuzzy(query, &c.name) {
                    return Some((m.score, ix, m.positions));
                }
                let by_alias = c
                    .aliases
                    .iter()
                    .filter_map(|a| fuzzy(query, a))
                    .max_by_key(|m| m.score);
                by_alias.map(|m| (m.score, ix, Vec::new()))
            })
            .collect();
        // Best first; equal scores keep the agent's order.
        found.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
        found.truncate(limit);
        if found.is_empty() {
            continue;
        }
        rows.push(SlashRow::Heading(SlashSection::Kind(kind)));
        rows.extend(
            found
                .into_iter()
                .map(|(_, ix, positions)| SlashRow::Item { ix, positions }),
        );
    }
    rows
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
