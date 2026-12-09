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
