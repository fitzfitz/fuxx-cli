//! Codex's skills and own commands (M11ay Task 3): `skills/list` fills the `/` list, a named skill rides on the turn
//! as a `skill` input, and `/review` and `/goal` are Codex's own requests (fixtures recorded in Task 0).

mod common;

use common::*;
use fuxx_acp::{AcpEvent, AgentClient, StopReason};
use fuxx_codex::CodexClient;
use serde_json::{Value, json};

const INIT_OK: &str = r#"{"id":1,"result":{"userAgent":"fuxx/0.174.0","codexHome":"~/.codex"}}"#;

fn methods(out: &[String]) -> Vec<String> {
    out.iter()
        .map(|l| parse(l)["method"].as_str().unwrap_or("").to_string())
        .collect()
}

/// The request for `method` among `out`.
fn asked(out: &[String], method: &str) -> Value {
    out.iter()
        .map(|l| parse(l))
        .find(|v| v["method"] == method)
        .unwrap_or_else(|| panic!("no {method} in {out:?}"))
}

/// A client whose thread `t-1` is open, and what it wrote as it opened.
fn opened() -> (CodexClient, Vec<String>) {
    let mut c = client(None);
    c.hello();
    let (_, out) = feed(
        &mut c,
        &format!("{INIT_OK}\n{{\"id\":4,\"result\":{{\"thread\":{{\"id\":\"t-1\"}}}}}}"),
    );
    (c, out)
}

/// An open client that has read the recorded skills, and the events that gave.
fn with_skills() -> (CodexClient, Vec<AcpEvent>) {
    let (mut c, out) = opened();
    let id = asked(&out, "skills/list")["id"].as_i64().unwrap();
    let (events, _) = feed(
        &mut c,
        &renumber(include_str!("fixtures/codex-skills.jsonl"), &[(2, id)]),
    );
    (c, events)
}

fn turn_input(out: &[String]) -> Value {
    asked(out, "turn/start")["params"]["input"].clone()
}

#[test]
fn skills_list_fills_the_catalog() {
    let (_, out) = opened();
    assert_eq!(
        asked(&out, "skills/list")["params"],
        json!({"cwds": ["/tmp/fx"]})
    );
    let (_, events) = with_skills();
    let catalog = events
        .iter()
        .rev()
        .find_map(|e| match e {
            AcpEvent::Catalog(c) => Some(c.clone()),
            _ => None,
        })
        .expect("a catalog");
    let commands: Vec<(&str, &str)> = catalog
        .commands
        .iter()
        .map(|c| (c.name.as_str(), c.description.as_str()))
        .collect();
    assert_eq!(
        commands,
        [
            ("review", "Review the uncommitted changes"),
            ("goal", "Set or show the goal"),
            ("example-skill", "An example skill"),
            ("tidy", "Tidy the code"),
        ]
    );
    assert!(events.contains(&AcpEvent::Skills(vec![
        "example-skill".into(),
        "tidy".into()
    ])));
}

#[test]
fn skill_input_for_a_named_skill() {
    let (mut c, _) = with_skills();
    let out = c.act(send("$tidy fix the lints")).lines;
    assert_eq!(
        turn_input(&out),
        json!([
            {"type": "text", "text": "$tidy fix the lints"},
            {"type": "skill", "name": "tidy", "path": "/repo/.agents/skills/tidy/SKILL.md"},
        ])
    );
}

#[test]
fn skill_input_only_for_names_still_in_the_text() {
    let (mut c, _) = with_skills();
    let out = c.act(send("$tidyish and tidy, no skill")).lines;
    assert_eq!(
        turn_input(&out),
        json!([{"type": "text", "text": "$tidyish and tidy, no skill"}])
    );
}

#[test]
fn review_is_a_request() {
    let (mut c, _) = opened();
    let out = c.act(send("/review")).lines;
    assert_eq!(methods(&out), ["review/start"]);
    assert_eq!(
        parse(&out[0])["params"],
        json!({"threadId": "t-1", "target": {"type": "uncommittedChanges"}})
    );
    // It runs as a turn: a message sent meanwhile waits.
    assert!(c.act(send("next")).lines.is_empty());
}

#[test]
fn review_fixture_shows_the_findings() {
    let (mut c, _) = opened();
    let out = c.act(send("/review")).lines;
    let id = parse(&out[0])["id"].as_i64().unwrap();
    let (events, _) = feed(
        &mut c,
        &renumber(include_str!("fixtures/codex-review.jsonl"), &[(3, id)]),
    );
    let said =
        "The only change adds a line to notes.txt and does not introduce a correctness issue.";
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AcpEvent::MessageDone { text, .. } if text == said)),
        "{events:?}"
    );
}

#[test]
fn goal_sets_the_goal() {
    let (mut c, _) = opened();
    let out = c.act(send("/goal ship M11ay")).lines;
    assert_eq!(methods(&out), ["thread/goal/set"]);
    assert_eq!(
        parse(&out[0])["params"],
        json!({"threadId": "t-1", "objective": "ship M11ay"})
    );
    let id = parse(&out[0])["id"].as_i64().unwrap();
    let answer = json!({"id": id, "result": {"goal": {"threadId": "t-1", "objective": "ship M11ay", "status": "active"}}});
    let (events, _) = feed(&mut c, &answer.to_string());
    // The tab counted `/goal` as a message: the answer ends it (the review's Critical #1).
    assert_eq!(
        events,
        vec![
            AcpEvent::Notice("Goal: ship M11ay".into()),
            AcpEvent::TurnDone {
                stop: StopReason::EndTurn
            }
        ]
    );
    // Not a turn: the next message goes at once.
    assert_eq!(methods(&c.act(send("go")).lines), ["turn/start"]);
}

#[test]
fn bare_goal_shows_the_goal() {
    let (mut c, _) = opened();
    let out = c.act(send("/goal")).lines;
    assert_eq!(methods(&out), ["thread/goal/get"]);
    assert_eq!(parse(&out[0])["params"], json!({"threadId": "t-1"}));
    let id = parse(&out[0])["id"].as_i64().unwrap();
    let (events, _) = feed(
        &mut c,
        &json!({"id": id, "result": {"goal": null}}).to_string(),
    );
    assert_eq!(
        events,
        vec![
            AcpEvent::Notice("No goal set".into()),
            AcpEvent::TurnDone {
                stop: StopReason::EndTurn
            }
        ]
    );
}

#[test]
fn files_stay_text() {
    let (mut c, _) = opened();
    let out = c
        .act(fuxx_acp::AcpAction::Send {
            text: "read src/main.rs".into(),
            images: Vec::new(),
            files: vec!["/tmp/fx/src/main.rs".into()],
            tag: None,
        })
        .lines;
    assert_eq!(
        turn_input(&out),
        json!([{"type": "text", "text": "read src/main.rs"}])
    );
}
