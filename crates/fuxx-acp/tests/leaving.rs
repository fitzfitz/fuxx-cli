//! The session `/new` and `/clear` leave (the chore after M11bl): closed, so its processes don't stay for the tab's
//! life; kept while a command it started still runs, and closed once that ends.

mod common;

use common::*;
use fuxx_acp::{AcpAction, AcpClient, AcpEvent, AcpProfile, OpenOptions, SessionId};
use serde_json::json;

/// An agent that can close a session, as its `initialize` says.
const INIT_CLOSES: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true,"sessionCapabilities":{"close":{}}}}}"#;

/// A client of `profile` with session `s-1` open, whose agent can close one.
fn open_with(profile: &'static dyn AcpProfile) -> AcpClient {
    let mut c = AcpClient::new(
        profile,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: None,
            branch: None,
            client_version: "0.17.0".into(),
            prompt_suggestions: true,
            instructions: None,
            tools: None,
        },
    );
    c.hello();
    let opened = json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s-1"}});
    feed(&mut c, &format!("{INIT_CLOSES}\n{opened}"));
    c
}

fn claude() -> AcpClient {
    open_with(&fuxx_acp::profiles::claude::PROFILE)
}

/// Each line's method and the session it names.
fn asked(out: &[String]) -> Vec<(String, String)> {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    out.iter()
        .map(|l| parse(l))
        .map(|v| (text(&v["method"]), text(&v["params"]["sessionId"])))
        .collect()
}

fn pair(method: &str, session: &str) -> (String, String) {
    (method.into(), session.into())
}

/// Claude's list of what runs in `session`'s background.
fn runs(session: &str, tasks: serde_json::Value) -> String {
    json!({"jsonrpc": "2.0", "method": "_claude/sdkMessage", "params": {"sessionId": session,
        "message": {"type": "system", "subtype": "background_tasks_changed", "tasks": tasks}}})
    .to_string()
}

fn server() -> serde_json::Value {
    json!([{"task_id": "b1", "task_type": "local_bash", "description": "Dev server"}])
}

#[test]
fn a_fresh_session_closes_the_one_it_replaces() {
    let mut c = claude();
    let out = c.act(AcpAction::NewSession).lines;
    assert_eq!(
        asked(&out),
        [pair("session/close", "s-1"), pair("session/new", "")]
    );
}

#[test]
fn an_agent_that_cannot_close_is_not_asked_to() {
    let mut c = ready_as(&fuxx_acp::profiles::claude::PROFILE, "s-1");
    let out = c.act(AcpAction::NewSession).lines;
    assert_eq!(asked(&out), [pair("session/new", "")]);
}

#[test]
fn a_session_whose_command_still_runs_closes_once_it_ends() {
    let mut c = claude();
    feed(&mut c, &runs("s-1", server()));
    let out = c.act(AcpAction::NewSession).lines;
    assert_eq!(asked(&out), [pair("session/new", "")], "its server runs on");
    feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":3,"result":{"sessionId":"s-2"}}"#,
    );
    // The new session's own list says nothing of the old one's.
    let (_, out) = feed(&mut c, &runs("s-2", json!([])));
    assert!(out.is_empty(), "{out:?}");
    let (_, out) = feed(&mut c, &runs("s-1", json!([])));
    assert_eq!(asked(&out), [pair("session/close", "s-1")]);
    // Said again: closed once.
    let (_, out) = feed(&mut c, &runs("s-1", json!([])));
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn a_command_that_ended_before_keeps_no_session() {
    let mut c = claude();
    feed(&mut c, &runs("s-1", server()));
    feed(&mut c, &runs("s-1", json!([])));
    let out = c.act(AcpAction::NewSession).lines;
    assert_eq!(
        asked(&out),
        [pair("session/close", "s-1"), pair("session/new", "")]
    );
}

/// A subagent is stopped by `/new`, and an `ambient` task is Claude's own: neither is a command of yours.
#[test]
fn only_a_command_keeps_the_session() {
    let mut c = claude();
    let others = json!([
        {"task_id": "a1", "task_type": "local_agent", "description": "Count lines"},
        {"task_id": "w1", "task_type": "local_bash", "ambient": true, "description": "Watcher"}
    ]);
    feed(&mut c, &runs("s-1", others));
    let out = c.act(AcpAction::NewSession).lines;
    assert_eq!(
        asked(&out),
        [pair("session/close", "s-1"), pair("session/new", "")]
    );
}

/// While the fresh session opens, every update counts as the main agent's; the closed one's last must not.
#[test]
fn a_closed_session_says_no_more() {
    let mut c = claude();
    c.act(AcpAction::NewSession);
    let last = |session: &str| {
        json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session,
            "update": {"sessionUpdate": "current_mode_update", "currentModeId": "plan"}}})
        .to_string()
    };
    let (events, _) = feed(&mut c, &last("s-1"));
    assert_eq!(events, vec![]);
    let opened = r#"{"jsonrpc":"2.0","id":4,"result":{"sessionId":"s-2"}}"#;
    let (events, _) = feed(&mut c, opened);
    let started = AcpEvent::Started {
        session: SessionId("s-2".into()),
        model: None,
    };
    assert_eq!(events, vec![started]);
    // An agent that refuses the close: nothing to tell you.
    let refused = r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32603,"message":"no"}}"#;
    let (events, out) = feed(&mut c, refused);
    assert!(events.is_empty() && out.is_empty(), "{events:?} {out:?}");
}

/// agy runs every session in one process and doesn't say what a turn left running: closing could end your server unseen.
#[test]
fn an_agent_with_one_process_for_all_keeps_its_session() {
    let mut c = open_with(&fuxx_acp::profiles::agy::PROFILE);
    let out = c.act(AcpAction::NewSession).lines;
    assert_eq!(asked(&out), [pair("session/new", "")]);
}
