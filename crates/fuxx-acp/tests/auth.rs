//! Logging in (M11aw Task 3): fuxx says it can run an agent's terminal login, and reads the ones each agent offers at
//! `initialize` (recorded in M11aw Task 0, note 97) as `AcpEvent::LoginMethods`.

mod common;

use common::*;
use fuxx_acp::{AcpClient, AcpEvent, AcpProfile, LoginMethod, OpenOptions, profiles};
use serde_json::Value;

/// The events a client for `profile` gives when the agent answers `initialize` with fixture `name`.
fn initialize(profile: &'static dyn AcpProfile, name: &str) -> Vec<AcpEvent> {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let reply: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    init_line(profile, &reply.to_string())
}

fn init_line(profile: &'static dyn AcpProfile, line: &str) -> Vec<AcpEvent> {
    let mut c = AcpClient::new(
        profile,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: None,
            branch: None,
            client_version: "0.13.16".into(),
            prompt_suggestions: false,
            instructions: None,
            tools: None,
        },
    );
    c.hello();
    feed(&mut c, line).0
}

fn logins(events: &[AcpEvent]) -> Vec<LoginMethod> {
    events
        .iter()
        .find_map(|e| match e {
            AcpEvent::LoginMethods(list) => Some(list.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| w.to_string()).collect()
}

#[test]
fn terminal_login_methods_are_read_from_initialize() {
    // Claude's adapter names its own command (node and its script) in `_meta`.
    let claude = logins(&initialize(
        &profiles::claude::PROFILE,
        "acp-claude-initialize.json",
    ));
    assert_eq!(
        claude
            .iter()
            .map(|m| (m.id.as_str(), m.name.as_str()))
            .collect::<Vec<_>>(),
        [
            ("claude-ai-login", "Claude Subscription"),
            ("console-login", "Anthropic Console")
        ]
    );
    assert_eq!(
        claude[0].command,
        words(&[
            "/opt/homebrew/bin/node",
            "/opt/homebrew/bin/claude-agent-acp",
            "--cli",
            "auth",
            "login",
            "--claudeai"
        ])
    );
    // opencode offers its CLI's login in the older `_meta` form only.
    let opencode = logins(&initialize(
        &profiles::opencode::PROFILE,
        "acp-opencode-initialize.json",
    ));
    assert_eq!(opencode.len(), 1);
    assert_eq!(opencode[0].command, words(&["opencode", "auth", "login"]));
    // agy's `terminal` method: its args go after the command that starts it (`agy acp`).
    let agy = logins(&initialize(
        &profiles::agy::PROFILE,
        "acp-agy-initialize.json",
    ));
    assert_eq!(
        agy.iter()
            .map(|m| (m.id.as_str(), m.command.clone()))
            .collect::<Vec<_>>(),
        [("terminal-login", words(&["agy", "acp", "--login"]))]
    );
}

#[test]
fn an_agent_with_no_terminal_login_reports_none() {
    let events = initialize(&profiles::gemini::PROFILE, "acp-gemini-initialize.json");
    assert!(logins(&events).is_empty());
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, AcpEvent::LoginMethods(_)))
    );
}

#[test]
fn a_strange_login_method_never_stops_the_session() {
    let line = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{},"authMethods":[{"weird":1},"no",{"id":"t","name":"Terminal","type":"terminal","args":["--login"]}]}}"#;
    let mut c = client(None);
    c.hello();
    let (events, lines) = feed(&mut c, line);
    assert_eq!(
        logins(&events)
            .iter()
            .map(|m| m.command.clone())
            .collect::<Vec<_>>(),
        [words(&["test-agent", "--login"])]
    );
    assert!(lines.iter().any(|l| l.contains("session/new")), "{lines:?}");
}
