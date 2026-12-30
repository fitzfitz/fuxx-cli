//! M11ax Task 2: the profiles for opencode and Gemini, and the generic one for an agent added by its command —
//! driven by the real runs recorded in Task 0 (note 96).

mod common;

use common::*;
use fuxx_acp::profiles::{gemini, generic::Generic, opencode};
use fuxx_acp::{AcpClient, AcpEvent, AcpProfile, Catalog, OpenOptions};

fn client_for(profile: &'static dyn AcpProfile) -> AcpClient {
    AcpClient::new(
        profile,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: None,
            branch: None,
            client_version: "0.13.17".into(),
            prompt_suggestions: true,
            instructions: None,
            tools: None,
        },
    )
}

/// A fixture's plain turn through `profile`: every event.
fn plain_turn(profile: &'static dyn AcpProfile, fixture: &str) -> Vec<AcpEvent> {
    let mut c = client_for(profile);
    c.hello();
    c.act(send("Reply with exactly: hello from fuxx"));
    feed(&mut c, fixture).0
}

fn last_catalog(events: &[AcpEvent]) -> Catalog {
    events
        .iter()
        .rev()
        .find_map(|e| match e {
            AcpEvent::Catalog(c) => Some(c.clone()),
            _ => None,
        })
        .expect("the session's menus")
}

fn login_error(profile: &'static dyn AcpProfile, error: &str) -> Vec<AcpEvent> {
    let mut c = client_for(profile);
    c.hello();
    feed(&mut c, &format!("{INIT_OK}\n{error}")).0
}

#[test]
fn opencode_plain_turn_fixture() {
    let events = plain_turn(
        &opencode::PROFILE,
        include_str!("fixtures/acp-opencode-plain.jsonl"),
    );
    insta::assert_debug_snapshot!(story(events));
}

#[test]
fn gemini_plain_turn_fixture() {
    let events = plain_turn(
        &gemini::PROFILE,
        include_str!("fixtures/acp-gemini-plain.jsonl"),
    );
    insta::assert_debug_snapshot!(story(events));
}

#[test]
fn opencode_catalog_has_models_and_modes() {
    let events = plain_turn(
        &opencode::PROFILE,
        include_str!("fixtures/acp-opencode-plain.jsonl"),
    );
    let catalog = last_catalog(&events);
    // opencode says both as config options: `mode` (build | plan) and `model`.
    assert_eq!(catalog.current("mode"), Some("build"));
    assert_eq!(catalog.current("model"), Some("opencode/big-pickle"));
}

#[test]
fn gemini_catalog_has_models_and_modes() {
    let events = plain_turn(
        &gemini::PROFILE,
        include_str!("fixtures/acp-gemini-plain.jsonl"),
    );
    let catalog = last_catalog(&events);
    let modes: Vec<&str> = catalog.modes.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(modes, ["default", "autoEdit", "yolo", "plan"]);
    assert_eq!(catalog.current_mode.as_deref(), Some("default"));
    // Task 5: Gemini's models come from its unstable `models` field (no model config option).
    assert_eq!(catalog.current("model"), Some("auto"));
}

/// Task 5: Gemini's model menu — a model option made from `models`, set through `session/set_model`.
#[test]
fn gemini_models_from_fixture() {
    let mut c = client_for(&gemini::PROFILE);
    c.hello();
    let fixture = include_str!("fixtures/acp-gemini-plain.jsonl");
    let open: String = fixture.lines().take(2).collect::<Vec<_>>().join("\n");
    let (events, _) = feed(&mut c, &open);
    let model = last_catalog(&events)
        .options
        .into_iter()
        .find(|o| o.category.as_deref() == Some("model"))
        .expect("a model option");
    let ids: Vec<&str> = model.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(ids[0], "auto");
    assert!(ids.contains(&"gemini-3.5-flash-lite"));
    let out = c.act(fuxx_acp::AcpAction::SetConfig {
        option: model.id.clone(),
        value: "gemini-3.5-flash-lite".into(),
    });
    let sent = parse(&out.lines[0]);
    assert_eq!(sent["method"], "session/set_model");
    assert_eq!(sent["params"]["modelId"], "gemini-3.5-flash-lite");
    let id = sent["id"].clone();
    let (events, _) = feed(
        &mut c,
        &format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{}}}}"#),
    );
    assert!(events.iter().any(|e| matches!(e,
        AcpEvent::Applied { value, refused: None, .. } if value == "gemini-3.5-flash-lite")));
    assert_eq!(
        last_catalog(&events).current("model"),
        Some("gemini-3.5-flash-lite")
    );
}

/// An agent whose config options carry a model keeps them: `models` is read only when they don't.
#[test]
fn opencode_keeps_its_model_option() {
    let events = plain_turn(
        &opencode::PROFILE,
        include_str!("fixtures/acp-opencode-plain.jsonl"),
    );
    let catalog = last_catalog(&events);
    let models = catalog
        .options
        .iter()
        .filter(|o| o.category.as_deref() == Some("model"))
        .count();
    assert_eq!(models, 1);
}

#[test]
fn gemini_login_needed_says_how() {
    // Task 0's run with no login: session/new fails -32000 with Gemini's words.
    let err = r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32000,"message":"Gemini API key is missing or not configured."}}"#;
    assert_eq!(
        login_error(&gemini::PROFILE, err),
        [AcpEvent::Error(
            "Gemini isn't logged in: run `gemini` in a terminal and sign in".into()
        )]
    );
}

#[test]
fn opencode_login_needed_says_how() {
    // opencode ran with no login for its free models (Task 0); its login method is `opencode auth login`.
    let err =
        r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32000,"message":"Authentication required"}}"#;
    assert_eq!(
        login_error(&opencode::PROFILE, err),
        [AcpEvent::Error(
            "opencode isn't logged in: run `opencode auth login` in a terminal".into()
        )]
    );
}

#[test]
fn the_profiles_start_opencode_and_gemini_in_their_machine_mode() {
    assert_eq!(opencode::PROFILE.command(), ["opencode", "acp"]);
    assert_eq!(opencode::PROFILE.program(), "opencode");
    assert_eq!(gemini::PROFILE.command(), ["gemini", "--acp"]);
    assert_eq!(gemini::PROFILE.program(), "gemini");
}

#[test]
fn the_generic_profile_runs_its_command() {
    let kimi: &'static Generic = Box::leak(Box::new(Generic::new(vec![
        "kimi".to_string(),
        "acp".to_string(),
    ])));
    assert_eq!(kimi.command(), ["kimi", "acp"]);
    assert_eq!(kimi.program(), "kimi");
    assert_eq!(kimi.login_hint(), None);
    // It runs a turn like any agent (no extras).
    let events = plain_turn(kimi, include_str!("fixtures/acp-opencode-plain.jsonl"));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AcpEvent::TurnDone { .. }))
    );
}
