//! A fresh thread and a compaction (M11ay `/new`, `/clear`, `/compact`): each held behind the messages before it, like
//! a message; the compaction's own turn shows the compaction line (fixture recorded in M11ay Task 0).

mod common;

use common::*;
use fuxx_acp::{AcpAction, AcpEvent, AgentClient, CompactionState, SessionId};
use fuxx_codex::CodexClient;
use serde_json::json;

const INIT_OK: &str = r#"{"id":1,"result":{"userAgent":"fuxx/0.174.0","codexHome":"~/.codex"}}"#;

/// A client whose thread `example-id` is open (the recordings' scrubbed id: M11bj reads another thread as a subagent's) (initialize 1, account 2, models 3, thread/start 4).
fn ready() -> CodexClient {
    let mut c = client(None);
    c.hello();
    feed(
        &mut c,
        &format!("{INIT_OK}\n{{\"id\":4,\"result\":{{\"thread\":{{\"id\":\"example-id\"}}}}}}"),
    );
    c
}

fn methods(out: &[String]) -> Vec<String> {
    out.iter()
        .map(|l| parse(l)["method"].as_str().unwrap_or("").to_string())
        .collect()
}

fn completed(turn: &str) -> String {
    json!({"method": "turn/completed", "params": {"threadId": "example-id", "turn": {"id": turn, "status": "completed"}}})
        .to_string()
}

#[test]
fn new_conversation_is_held_behind_queued_sends() {
    let mut c = ready();
    assert_eq!(methods(&c.act(send("a")).lines), ["turn/start"]);
    assert!(c.act(send("b")).lines.is_empty());
    let new = c.act(AcpAction::NewSession);
    assert!(new.lines.is_empty() && new.events.is_empty(), "held");
    let (_, out) = feed(&mut c, &completed("turn-a"));
    assert_eq!(methods(&out), ["turn/start"]);
    assert_eq!(parse(&out[0])["params"]["input"][0]["text"], "b");
    let (events, out) = feed(&mut c, &completed("turn-b"));
    assert_eq!(events.last(), Some(&AcpEvent::Cleared));
    assert_eq!(methods(&out), ["thread/start"]);
    assert_eq!(parse(&out[0])["params"]["cwd"], "/tmp/fx");
    let id = parse(&out[0])["id"].as_i64().unwrap();
    let (events, _) = feed(
        &mut c,
        &json!({"id": id, "result": {"thread": {"id": "t-2"}}}).to_string(),
    );
    assert!(events.contains(&AcpEvent::Started {
        session: SessionId("t-2".into()),
        model: None
    }));
    let next = c.act(send("c")).lines;
    assert_eq!(parse(&next[0])["params"]["threadId"], "t-2");
}

#[test]
fn compact_starts_thread_compaction() {
    let mut c = ready();
    let out = c.act(AcpAction::Compact).lines;
    assert_eq!(methods(&out), ["thread/compact/start"]);
    assert_eq!(parse(&out[0])["params"], json!({"threadId": "example-id"}));
    let id = parse(&out[0])["id"].as_i64().unwrap();
    // A message sent while it compacts waits for the compaction's turn to end.
    assert!(c.act(send("after")).lines.is_empty());
    let fixture = include_str!("fixtures/codex-compact.jsonl");
    let (events, out) = feed(&mut c, &renumber(fixture, &[(6, id)]));
    let states: Vec<&CompactionState> = events
        .iter()
        .filter_map(|e| match e {
            AcpEvent::Compaction { state, .. } => Some(state),
            _ => None,
        })
        .collect();
    assert_eq!(
        states,
        [&CompactionState::Running, &CompactionState::Done],
        "the compaction line runs, then settles"
    );
    assert_eq!(methods(&out), ["turn/start"], "then the held message goes");
    assert_eq!(parse(&out[0])["params"]["input"][0]["text"], "after");
}

#[test]
fn a_refused_compaction_says_why_and_frees_the_queue() {
    let mut c = ready();
    let out = c.act(AcpAction::Compact).lines;
    let id = parse(&out[0])["id"].as_i64().unwrap();
    assert!(c.act(send("after")).lines.is_empty());
    let (events, out) = feed(
        &mut c,
        &json!({"id": id, "error": {"code": -32600, "message": "nothing to compact"}}).to_string(),
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AcpEvent::TurnFailed(w) if w.contains("nothing to compact")))
    );
    assert_eq!(methods(&out), ["turn/start"]);
}

#[test]
fn a_fresh_thread_keeps_the_chosen_model_and_effort() {
    let mut c = ready();
    c.act(AcpAction::SetConfig {
        option: "model".into(),
        value: "gpt-chosen".into(),
    });
    c.act(AcpAction::SetConfig {
        option: "effort".into(),
        value: "high".into(),
    });
    let out = c.act(AcpAction::NewSession).lines;
    let id = parse(&out[0])["id"].as_i64().unwrap();
    // The new thread answers with Codex's default; the choice still rides on the next turn.
    feed(
        &mut c,
        &json!({"id": id, "result": {"thread": {"id": "t-2"}, "model": "gpt-default", "reasoningEffort": "low"}})
            .to_string(),
    );
    let next = c.act(send("hi")).lines;
    let settings = &parse(&next[0])["params"]["collaborationMode"]["settings"];
    assert_eq!(settings["model"], "gpt-chosen");
    assert_eq!(settings["reasoning_effort"], "high");
}
