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

/// Added agents follow the settings (one test: the registry is the program's own). A line makes a preset and a Native
/// provider; a new command replaces it; a removed line forgets it (the review). An added agent offers no "in a
/// terminal" row: its command is a server, not a CLI (the review).
#[test]
fn added_agents_follow_the_settings() {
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
    crate::providers::acp::set_added(&added);
    let kimi = by_name("kimi+native").expect("the added agent");
    assert_eq!(kimi.argv(&start(None)), ["kimi", "acp"]);
    assert_eq!(kimi.info().label, "kimi");
    assert_eq!(kimi.info().badge, "KI");
    assert_eq!(kimi.info().logo, None, "an added agent keeps its letters");
    assert!(!kimi.has_usage(), "an added agent has no usage icon");
    assert!(by_name("kimi").is_some(), "its preset finds it");
    assert!(!crate::providers::acp::runs_in_terminal("kimi"));
    assert!(crate::providers::acp::runs_in_terminal("codex"));
    // A new command replaces it.
    crate::providers::acp::set_added(&[("kimi".into(), vec!["kimi".into(), "serve".into()])]);
    assert_eq!(
        by_name("kimi+native").unwrap().argv(&start(None)),
        ["kimi", "serve"]
    );
    // The line removed: forgotten — its preset (now perhaps an `agent-preset`) runs in a terminal again.
    crate::providers::acp::set_added(&[]);
    assert!(by_name("kimi+native").is_none());
    assert!(by_name("kimi").is_none());
    assert!(!crate::providers::acp::native_only("kimi"));
}

/// The review: the classic view types `<cli> resume <id>` into a shell, so an id from the agent or the restore file
/// must be only letters, digits, `-` and `_`.
#[test]
fn codex_and_opencode_ids_refuse_shell_words() {
    for agent in ["codex", "opencode"] {
        let p = by_name(agent).unwrap();
        assert!(p.is_conversation_id("01a23f6c-1684-7841-9f20-548fb471a273"));
        assert!(p.is_conversation_id("ses_dc09148b3ffelFD4DR52omzs0T"));
        for bad in [
            "x;open$IFS-a$IFS'Calculator'",
            "a`b`",
            "$(id)",
            "a|b",
            "../x",
            "",
        ] {
            assert!(!p.is_conversation_id(bad), "{agent}: {bad:?}");
        }
    }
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
    let cwd = fuxx_base::test_temp::dir("missing-codex");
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
