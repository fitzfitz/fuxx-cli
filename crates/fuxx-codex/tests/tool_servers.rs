//! Tool servers (M11bf): fuxx's own reaches a thread through its `config`; before a tool of any server runs, Codex
//! asks with an elicitation, answered as a permission (recorded with Codex 0.180, ids and server name scrubbed).

mod common;

use common::*;
use fuxx_acp::{
    AcpAction, AcpEvent, AgentClient, OpenOptions, PermKind, PermissionAsk, RpcId, SessionId,
    ToolServer,
};
use fuxx_codex::CodexClient;
use serde_json::{Value, json};
use std::time::Duration;

const TOOL_ASK: &str = include_str!("fixtures/codex-tool-ask.jsonl");

fn server() -> ToolServer {
    ToolServer {
        name: "fuxx_tabs".into(),
        command: "/bin/fuxx".into(),
        args: vec!["tab-tools".into()],
        env: vec![("FUXX_TABS_SECRET".into(), "s3cret".into())],
        call_limit: Duration::from_secs(1530),
    }
}

fn open(resume: Option<&str>, tools: Option<ToolServer>) -> (CodexClient, Vec<String>) {
    let mut c = CodexClient::new(OpenOptions {
        cwd: "/tmp/fx".into(),
        resume: resume.map(|s| SessionId(s.into())),
        branch: None,
        client_version: "0.13.17".into(),
        prompt_suggestions: true,
        instructions: None,
        tools,
    });
    c.hello();
    let (_, out) = feed(&mut c, &json!({"id": 1, "result": {}}).to_string());
    (c, out)
}

fn expected() -> Value {
    json!({"mcp_servers": {"fuxx_tabs": {
        "command": "/bin/fuxx",
        "args": ["tab-tools"],
        "env": {"FUXX_TABS_SECRET": "s3cret"},
        "tool_timeout_sec": 1530,
    }}})
}

#[test]
fn a_thread_starts_and_resumes_with_the_server() {
    let (_, out) = open(None, Some(server()));
    assert_eq!(
        sent(&out, "thread/start")[0]["params"]["config"],
        expected()
    );
    let (_, out) = open(Some("t1"), Some(server()));
    assert_eq!(
        sent(&out, "thread/resume")[0]["params"]["config"],
        expected()
    );
    let (_, out) = open(None, None);
    assert!(
        sent(&out, "thread/start")[0]["params"]
            .get("config")
            .is_none()
    );
}

#[test]
fn a_fresh_thread_has_it_too() {
    let (mut c, _) = open(None, Some(server()));
    let opened = json!({"id": 4, "result": {"thread": {"id": "example-id"}}}).to_string();
    feed(&mut c, &opened);
    let out = c.act(AcpAction::NewSession).lines;
    assert_eq!(
        sent(&out, "thread/start")[0]["params"]["config"],
        expected()
    );
}

/// A client whose turn asked to run the tool: the ask, and the lines after it.
fn asked() -> (CodexClient, PermissionAsk) {
    let (mut c, _) = open(None, None);
    let opened = json!({"id": 4, "result": {"thread": {"id": "example-id"}}}).to_string();
    feed(&mut c, &opened);
    c.act(send("ask them"));
    let (events, _) = until_asked(&mut c, TOOL_ASK);
    let ask = events.into_iter().find_map(|e| match e {
        AcpEvent::Permission(p) => Some(p),
        _ => None,
    });
    (c, ask.expect("a permission"))
}

fn answer(action: impl Fn(RpcId) -> AcpAction) -> Value {
    let (mut c, ask) = asked();
    let out = c.act(action(ask.ask)).lines;
    assert_eq!(parse(&out[0])["id"], 0);
    parse(&out[0])["result"].clone()
}

#[test]
fn a_tool_ask_is_a_permission_about_its_running_step() {
    let (_, ask) = asked();
    assert_eq!(ask.call.id.0, "exec-1");
    assert_eq!(ask.call.title, "fuxx_tabs ask_tab");
    let input: Value = serde_json::from_str(&ask.call.raw_input.unwrap()).unwrap();
    assert_eq!(input, json!({"tab": "codex-1", "message": "hi"}));
    let kinds: Vec<PermKind> = ask.options.into_iter().map(|o| o.kind).collect();
    assert_eq!(
        kinds,
        [
            PermKind::AllowOnce,
            PermKind::AllowAlways,
            PermKind::RejectOnce
        ]
    );
}

#[test]
fn every_answer_in_codexs_own_words() {
    assert_eq!(
        answer(|ask| AcpAction::Allow { ask }),
        json!({"action": "accept", "content": {}})
    );
    assert_eq!(
        answer(|ask| AcpAction::AlwaysAllow { ask }),
        json!({"action": "accept", "content": {}, "_meta": {"persist": "session"}})
    );
    assert_eq!(
        answer(|ask| AcpAction::Deny { ask }),
        json!({"action": "decline"})
    );
}

#[test]
fn a_stop_cancels_the_ask() {
    let (mut c, _) = asked();
    feed(
        &mut c,
        r#"{"method":"turn/started","params":{"threadId":"example-id","turn":{"id":"turn-a"}}}"#,
    );
    let out = c.act(AcpAction::Interrupt).lines;
    let answer = out
        .iter()
        .map(|l| parse(l))
        .find(|v| v["id"] == 0 && v.get("result").is_some());
    assert_eq!(answer.unwrap()["result"], json!({"action": "cancel"}));
}

#[test]
fn any_other_form_a_server_sends_is_declined() {
    let (mut c, _) = open(None, None);
    let form = json!({"id": 9, "method": "mcpServer/elicitation/request", "params": {
        "threadId": "example-id", "serverName": "other", "mode": "url", "_meta": null,
        "message": "Log in", "url": "https://example.com", "elicitationId": "e1",
    }});
    let (events, out) = feed(&mut c, &form.to_string());
    assert!(events.is_empty());
    assert_eq!(parse(&out[0])["result"], json!({"action": "decline"}));
}

#[test]
fn a_tool_call_is_a_step_with_its_answer() {
    let (mut c, _) = open(None, None);
    let opened = json!({"id": 4, "result": {"thread": {"id": "example-id"}}}).to_string();
    feed(&mut c, &opened);
    c.act(send("ask them"));
    let (events, _) = feed(&mut c, TOOL_ASK);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AcpEvent::ToolStarted(call) if call.title == "fuxx_tabs ask_tab"))
    );
    assert!(events.iter().any(|e| matches!(
        e,
        AcpEvent::ToolFinished { id, ok: true, output: Some(said) } if id.0 == "exec-1" && said == "it is 42"
    )));
}

#[test]
fn a_failed_tool_call_says_why() {
    let (mut c, _) = open(None, None);
    let failed = json!({"method": "item/completed", "params": {"item": {
        "type": "mcpToolCall", "id": "x", "server": "fuxx_tabs", "tool": "ask_tab", "status": "failed",
        "result": null, "error": {"message": "timed out"},
    }}});
    let (events, _) = feed(&mut c, &failed.to_string());
    assert!(matches!(
        &events[..],
        [AcpEvent::ToolFinished { ok: false, output: Some(why), .. }] if why == "timed out"
    ));
}
