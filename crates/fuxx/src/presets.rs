//! Agent presets: the built-in five plus `agent-preset` and `custom-agent` lines from the settings file.
//! Pure and GPUI-free, so the rules are unit-tested.

use crate::settings::Entry;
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
mod tests {
    use super::*;

    /// Chore 41: the built-ins' own install commands (from each agent's docs, 2026-11-30); a
    /// program fuxx doesn't ship a preset for has none.
    #[test]
    fn install_commands_for_the_builtins_only() {
        assert_eq!(
            install_command("claude"),
            Some("curl -fsSL https://claude.ai/install.sh | bash")
        );
        assert_eq!(
            install_command("agy"),
            Some("curl -fsSL https://antigravity.google/install.sh | bash")
        );
        assert_eq!(
            install_command("opencode"),
            Some("curl -fsSL https://opencode.ai/install | bash")
        );
        assert_eq!(
            install_command("codex"),
            Some("npm install -g @openai/codex")
        );
        assert_eq!(install_command("aider"), None);
        assert_eq!(install_command(""), None);
    }

    #[test]
    fn provider_for_knows_the_builtins_not_an_unknown_agent() {
        for preset in builtins() {
            assert!(provider_for(&preset).is_some(), "{}", preset.name);
        }
        let aider = Preset {
            name: "aider".into(),
            command: "aider".into(),
        };
        assert!(provider_for(&aider).is_none());
    }

    /// A running program is a preset's agent when it is the preset's name or its command's
    /// first word (M11u): `claude` is, `make` isn't.
    #[test]
    fn a_running_program_is_known_by_its_preset() {
        let mut presets = builtins();
        presets.push(Preset {
            name: "aider".into(),
            command: "aider --model sonnet".into(),
        });
        let name = |program: &str| agent_for(program, &presets).map(|p| p.name.clone());
        assert_eq!(name("claude"), Some("claude".into()));
        assert_eq!(name("codex"), Some("codex".into()));
        assert_eq!(name("aider"), Some("aider".into()));
        assert_eq!(name("make"), None);
        assert_eq!(name("node"), None);
        assert_eq!(name(""), None);
    }

    fn e(value: &str) -> Entry {
        Entry {
            key: "agent-preset".into(),
            value: value.into(),
        }
    }
    fn names(p: &[Preset]) -> Vec<&str> {
        p.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn builtins_are_claude_agy_opencode_codex_gemini() {
        let b = builtins();
        assert_eq!(names(&b), ["claude", "agy", "opencode", "codex", "gemini"]);
        assert!(b.iter().all(|p| p.command == p.name));
    }

    #[test]
    fn extra_args_are_words_after_the_program() {
        let p = Preset {
            name: "claude".into(),
            command: "claude  --model sonnet".into(),
        };
        assert_eq!(extra_args(&p), ["--model", "sonnet"]);
        assert!(
            extra_args(&Preset {
                name: "x".into(),
                command: "x".into()
            })
            .is_empty()
        );
    }

    #[test]
    fn user_presets_add_replace_and_remove() {
        let (p, warnings) = from_entries(&[
            e("aider: aider --model sonnet"),
            e("claude: claude --continue \"fix: it\""),
            e("codex:"),
        ]);
        assert_eq!(names(&p), ["claude", "agy", "opencode", "gemini", "aider"]);
        assert_eq!(p[0].command, "claude --continue \"fix: it\"");
        assert_eq!(p[4].command, "aider --model sonnet");
        assert!(warnings.is_empty());
    }

    #[test]
    fn an_empty_value_resets_to_the_builtins() {
        assert_eq!(from_entries(&[e("codex:"), e("")]).0, builtins());
    }

    #[test]
    fn bad_lines_and_overflow_are_skipped_with_warnings() {
        let mut entries = vec![e("nocolon"), e(": cmd")];
        for i in 0..7 {
            entries.push(e(&format!("p{i}: run{i}")));
        }
        let (p, warnings) = from_entries(&entries);
        assert_eq!(p.len(), 9);
        assert_eq!(p[8].name, "p3");
        assert_eq!(warnings.len(), 3);
    }

    #[test]
    fn other_keys_are_ignored() {
        let other = Entry {
            key: "theme".into(),
            value: "x: y".into(),
        };
        assert_eq!(from_entries(&[other]).0, builtins());
    }
}
