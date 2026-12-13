//! Agent presets: the built-in five plus `agent-preset` and `custom-agent` lines from the settings file.
//! Pure and GPUI-free, so the rules are unit-tested.

use fuxx_base::config::Entry;
use serde::{Deserialize, Serialize};

/// An agent the user can start in a new session: a menu name and the command line it runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub command: String,
}

/// The preset a running `program` is the agent of (M11u): the one named so, or whose command
/// starts with it. None for anything else (a build, a server, an editor).
pub fn agent_for<'a>(program: &str, presets: &'a [Preset]) -> Option<&'a Preset> {
    let program = program.trim();
    if program.is_empty() {
        return None;
    }
    presets
        .iter()
        .find(|p| p.name == program || p.command.split_whitespace().next() == Some(program))
}

/// The provider that can run `preset` as an agent tab (M11aa), if fuxx has one by its name.
pub fn provider_for(preset: &Preset) -> Option<&'static dyn crate::providers::Provider> {
    crate::providers::by_name(&preset.name)
}

/// The words of the preset's command after the program, split on whitespace.
pub fn extra_args(preset: &Preset) -> Vec<String> {
    preset
        .command
        .split_whitespace()
        .skip(1)
        .map(String::from)
        .collect()
}

/// The menu holds at most this many presets (one per digit key).
pub const MAX_PRESETS: usize = 9;

/// The presets that exist before any `agent-preset` line.
pub fn builtins() -> Vec<Preset> {
    ["claude", "agy", "opencode", "codex", "gemini"]
        .into_iter()
        .map(|n| Preset {
            name: n.into(),
            command: n.into(),
        })
        .collect()
}

/// How to install the agent program `program`, for the built-ins only (chore 41: the Welcome
/// card shows it when one isn't found), as each agent's own docs give it (2026-11-30).
pub fn install_command(program: &str) -> Option<&'static str> {
    Some(match program {
        "claude" => "curl -fsSL https://claude.ai/install.sh | bash",
        "agy" => "curl -fsSL https://antigravity.google/install.sh | bash",
        "opencode" => "curl -fsSL https://opencode.ai/install | bash",
        "codex" => "npm install -g @openai/codex",
        "gemini" => "npm install -g @google/gemini-cli",
        _ => return None,
    })
}

/// The agents added by `custom-agent = name: command` lines (M11ax), each with its command's words (program
/// first), run as Native agent tabs; warnings for a bad line or a name fuxx's own agents have.
pub fn custom_agents(entries: &[Entry]) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    let mut added: Vec<(String, Vec<String>)> = Vec::new();
    let mut warnings = Vec::new();
    for entry in entries.iter().filter(|e| e.key == "custom-agent") {
        let parsed = entry
            .value
            .split_once(':')
            .map(|(n, c)| (n.trim(), c.split_whitespace().map(String::from).collect()))
            .filter(|(n, c): &(&str, Vec<String>)| !n.is_empty() && !c.is_empty());
        let Some((name, command)) = parsed else {
            warnings.push(format!(
                "custom-agent \"{}\": expected \"name: command\"",
                entry.value
            ));
            continue;
        };
        if builtins().iter().any(|p| p.name == name) {
            warnings.push(format!(
                "custom-agent \"{name}\": fuxx already has an agent by that name"
            ));
            continue;
        }
        added.retain(|(n, _)| n != name);
        added.push((name.to_string(), command));
    }
    (added, warnings)
}

/// Built-ins, then each `agent-preset` entry in order: `name: command` adds or replaces,
/// `name:` removes, an empty value resets; then each added agent (`custom-agent`). Returns the
/// presets and warnings for bad lines.
pub fn from_entries(entries: &[Entry]) -> (Vec<Preset>, Vec<String>) {
    let mut presets = builtins();
    let mut warnings = Vec::new();
    for entry in entries.iter().filter(|e| e.key == "agent-preset") {
        if entry.value.is_empty() {
            presets = builtins();
            continue;
        }
        let parsed = entry
            .value
            .split_once(':')
            .map(|(n, c)| (n.trim(), c.trim()))
            .filter(|(n, _)| !n.is_empty());
        let Some((name, command)) = parsed else {
            warnings.push(format!(
                "agent-preset \"{}\": expected \"name: command\"",
                entry.value
            ));
            continue;
        };
        if command.is_empty() {
            presets.retain(|p| p.name != name);
        } else if let Some(existing) = presets.iter_mut().find(|p| p.name == name) {
            existing.command = command.to_string();
        } else {
            presets.push(Preset {
                name: name.into(),
                command: command.into(),
            });
        }
    }
    let (added, added_warnings) = custom_agents(entries);
    warnings.extend(added_warnings);
    for (name, command) in added {
        presets.retain(|p| p.name != name);
        presets.push(Preset {
            name,
            command: command.join(" "),
        });
    }
    if presets.len() > MAX_PRESETS {
        let skipped: Vec<String> = presets
            .split_off(MAX_PRESETS)
            .into_iter()
            .map(|p| p.name)
            .collect();
        warnings.push(format!(
            "agent-preset: only {MAX_PRESETS} presets fit, skipped {}",
            skipped.join(", ")
        ));
    }
    (presets, warnings)
}

#[cfg(test)]
#[path = "presets_tests.rs"]
mod tests;
