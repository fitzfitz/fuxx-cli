//! M11ax Task 4: Codex, opencode, Gemini and agents you add by their command, as Native agent tabs: their providers
//! with their own look, their presets, the toggle (theirs is always Native), "in a terminal", install lines.

use super::*;
use crate::presets::{self, Preset};

fn preset(name: &str, command: &str) -> Preset {
    Preset {
        name: name.into(),
        command: command.into(),
    }
}

#[test]
fn codex_opencode_gemini_resolve_as_native_providers() {
    for (name, label, argv) in [
        ("codex", "Codex", vec!["codex", "app-server"]),
        ("opencode", "opencode", vec!["opencode", "acp"]),
        ("gemini", "Gemini", vec!["gemini", "--acp"]),
    ] {
        let p = by_name(name).unwrap_or_else(|| panic!("{name} resolves"));
        assert_eq!(p.info().name, name);
        assert_eq!(p.info().label, label);
        assert_eq!(p.argv(&start(None)), argv);
        let native = by_name(&format!("{name}+native")).expect("its Native id resolves");
        assert_eq!(native.catalog_key(), format!("{name}+native"));
    }
    assert_eq!(by_name("codex").unwrap().program(), "codex");
}

#[test]
fn the_classic_view_resumes_where_the_cli_can() {
    let codex = by_name("codex").unwrap();
    assert!(codex.is_conversation_id("01a23f6c-1684-7841-9f20-548fb471a273"));
    assert_eq!(codex.classic_argv("abc"), ["codex", "resume", "abc"]);
    let opencode = by_name("opencode").unwrap();
    assert_eq!(
        opencode.classic_argv("ses_1"),
        ["opencode", "--session", "ses_1"]
    );
    // Gemini's --resume takes "latest" or an index, not a session id: no classic view.
    assert!(
        !by_name("gemini")
            .unwrap()
            .is_conversation_id("fcfbcfe6-4c9e")
    );
}

#[test]
fn an_added_agent_line_makes_a_preset_and_provider() {
    let entries = [entry("custom-agent", "kimi: kimi acp")];
    let (list, warnings) = presets::from_entries(&entries);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(list.contains(&preset("kimi", "kimi acp")));
    let (added, _) = presets::custom_agents(&entries);
    assert_eq!(
        added,
        [(
            "kimi".to_string(),
            vec!["kimi".to_string(), "acp".to_string()]
        )]
    );
    crate::providers::acp::add("kimi", vec!["kimi".into(), "acp".into()]);
    let kimi = by_name("kimi+native").expect("the added agent");
    assert_eq!(kimi.argv(&start(None)), ["kimi", "acp"]);
    assert_eq!(kimi.info().label, "kimi");
    assert_eq!(kimi.info().badge, "KI");
    assert!(by_name("kimi").is_some(), "its preset finds it");
}

#[test]
fn a_bad_custom_agent_line_warns() {
    let (_, warnings) = presets::custom_agents(&[
        entry("custom-agent", "nonsense"),
        entry("custom-agent", "claude: my-claude acp"),
        entry("custom-agent", "empty:"),
    ]);
    assert_eq!(
        warnings,
        [
            "custom-agent \"nonsense\": expected \"name: command\"",
            "custom-agent \"claude\": fuxx already has an agent by that name",
            "custom-agent \"empty:\": expected \"name: command\"",
        ]
    );
}

#[test]
fn native_only_presets_open_agent_tabs_whatever_the_toggle() {
    for chosen in Protocol::ALL {
        assert_eq!(protocol::new_tab_provider("codex", chosen), "codex+native");
        assert_eq!(
            protocol::new_tab_provider("gemini", chosen),
            "gemini+native"
        );
    }
    assert_eq!(
        crate::workspace_agent::launch_plan_for(&preset("codex", "codex")),
        crate::workspace_agent::LaunchPlan::ShellThenAgent("codex")
    );
}

#[test]
fn claude_and_agy_follow_the_toggle() {
    assert_eq!(
        protocol::new_tab_provider("claude", Protocol::Stream),
        "claude"
    );
    assert_eq!(
        protocol::new_tab_provider("claude", Protocol::Acp),
        "claude+native"
    );
    assert_eq!(protocol::new_tab_provider("agy", Protocol::Stream), "agy");
}

#[test]
fn the_welcome_card_offers_the_install_lines() {
    assert!(presets::builtins().contains(&preset("gemini", "gemini")));
    assert_eq!(
        presets::install_command("gemini"),
        Some("npm install -g @google/gemini-cli")
    );
    assert_eq!(
        presets::install_command("codex"),
        Some("npm install -g @openai/codex")
    );
}

#[test]
fn a_missing_codex_says_how_to_install_it() {
    let cwd = crate::test_temp::dir("missing-codex");
    std::fs::create_dir_all(&cwd).unwrap();
    let here = Start { cwd, ..start(None) };
    assert_eq!(
        by_name("codex")
            .unwrap()
            .spawn_failure("No such file or directory (os error 2)", &here)
            .as_deref(),
        Some("`codex` isn't installed. Install it with: `npm install -g @openai/codex`")
    );
}

#[test]
fn a_native_only_preset_offers_run_in_terminal() {
    use crate::new_tab_menu::{AgentRow, Item, Line, Sources, results};
    let agents = [
        AgentRow {
            preset: 0,
            name: "claude".into(),
            provider: Some("claude"),
            found: crate::agent_detect::Found::Yes,
        },
        AgentRow {
            preset: 1,
            name: "codex".into(),
            provider: Some("codex"),
            found: crate::agent_detect::Found::Yes,
        },
    ];
    let lines = results(
        "c",
        &Sources {
            agents: &agents,
            tabs: &[],
            history: &[],
            files: false,
        },
    );
    let rows: Vec<(&Item, &str)> = lines
        .iter()
        .filter_map(|l| match l {
            Line::Row(r) => Some((&r.item, r.label.as_str())),
            Line::Heading(_) => None,
        })
        .collect();
    assert!(rows.contains(&(&Item::AgentInTerminal(1), "codex in a terminal")));
    assert!(!rows.iter().any(|(i, _)| **i == Item::AgentInTerminal(0)));
}
