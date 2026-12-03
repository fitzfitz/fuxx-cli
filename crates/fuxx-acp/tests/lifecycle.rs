//! The session's lifecycle (M11av Task 1): initialize → session/new or session/load → prompts and turns, through the
//! public door only. Recorded fixtures (Task 0) pin the agents' real shapes.

use fuxx_acp::{
    AcpAction, AcpClient, AcpEvent, AcpProfile, ImageBlock, OpenOptions, SessionId, StopReason,
};
use serde_json::{Value, json};

struct TestAgent;

impl AcpProfile for TestAgent {
    fn command(&self, extra: &[String]) -> Vec<String> {
        let mut argv = vec!["test-agent".to_string()];
        argv.extend_from_slice(extra);
        argv
    }
    fn program(&self) -> &'static str {
        "test-agent"
    }
    fn install_command(&self) -> &'static str {
        "true"
    }
}

static AGENT: TestAgent = TestAgent;

fn client(resume: Option<&str>) -> AcpClient {
    AcpClient::new(
        &AGENT,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: resume.map(|s| SessionId(s.into())),
            client_version: "0.13.16".into(),
        },
    )
}

fn parse(line: &str) -> Value {
    serde_json::from_str(line).expect("a JSON line")
}

/// Feeds `lines` (JSON objects, one per line) and gathers what comes out.
fn feed(c: &mut AcpClient, lines: &str) -> (Vec<AcpEvent>, Vec<String>) {
    let (mut events, mut out) = (Vec::new(), Vec::new());
    for line in lines.lines().filter(|l| !l.trim().is_empty()) {
        let o = c.on_line(line);
        events.extend(o.events);
        out.extend(o.lines);
    }
    (events, out)
}

fn send(text: &str) -> AcpAction {
    AcpAction::Send {
        text: text.into(),
        images: Vec::new(),
    }
}

const INIT_OK: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true}}}"#;
const NEW_OK: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s-new"}}"#;

/// A client with its session open (`s-new`), nothing pending.
fn ready() -> AcpClient {
    let mut c = client(None);
    c.hello();
    feed(&mut c, &format!("{INIT_OK}\n{NEW_OK}"));
    c
}

#[test]
fn hello_is_initialize_with_fuxx_capabilities() {
    let lines = client(None).hello();
    assert_eq!(lines.len(), 1);
    let v = parse(&lines[0]);
    assert_eq!(v["method"], "initialize");
    assert_eq!(v["id"], 1);
    assert_eq!(v["params"]["protocolVersion"], 1);
    assert_eq!(
        v["params"]["clientCapabilities"],
        json!({"plan": {}, "subagents": {}, "elicitation": {"form": {}},
               "session": {"promptSuggestions": {}, "notices": {}, "compaction": {}}})
    );
    assert_eq!(
        v["params"]["clientInfo"],
        json!({"name": "fuxx", "version": "0.13.16"})
    );
}

#[test]
fn unknown_request_gets_method_not_found() {
    let mut c = ready();
    let o = c.on_line(r#"{"jsonrpc":"2.0","id":7,"method":"x/unknown","params":{}}"#);
    assert!(o.events.is_empty());
    assert_eq!(o.lines.len(), 1);
    let v = parse(&o.lines[0]);
    assert_eq!(v["id"], 7);
    assert_eq!(v["error"]["code"], -32601);
}

#[test]
fn fresh_start_opens_session_new_with_cwd_and_no_mcp() {
    let mut c = client(None);
    c.hello();
    let (_, out) = feed(&mut c, INIT_OK);
    assert_eq!(out.len(), 1);
    let v = parse(&out[0]);
    assert_eq!(v["method"], "session/new");
    assert_eq!(v["params"], json!({"cwd": "/tmp/fx", "mcpServers": []}));
    let (events, _) = feed(&mut c, NEW_OK);
    assert_eq!(
        events,
        vec![AcpEvent::Started {
            session: SessionId("s-new".into()),
            model: None
        }]
    );
}

#[test]
fn resume_uses_session_load_when_offered() {
    let mut c = client(Some("s-old"));
    c.hello();
    let (_, out) = feed(&mut c, INIT_OK);
    let v = parse(&out[0]);
    assert_eq!(v["method"], "session/load");
    assert_eq!(
        v["params"],
        json!({"sessionId": "s-old", "cwd": "/tmp/fx", "mcpServers": []})
    );
    let (events, _) = feed(&mut c, r#"{"jsonrpc":"2.0","id":2,"result":{}}"#);
    assert_eq!(
        events,
        vec![AcpEvent::Started {
            session: SessionId("s-old".into()),
            model: None
        }]
    );
}

const RESUME_NOTICE: &str = "Couldn't resume — started a new conversation";

#[test]
fn resume_without_load_capability_starts_new_with_notice() {
    let mut c = client(Some("s-old"));
    c.hello();
    let (events, out) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}"#,
    );
    assert_eq!(parse(&out[0])["method"], "session/new");
    assert_eq!(events, vec![AcpEvent::Notice(RESUME_NOTICE.into())]);
}

#[test]
fn failed_load_falls_back_to_new_with_notice() {
    let mut c = client(Some("s-old"));
    c.hello();
    feed(&mut c, INIT_OK);
    let (events, out) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32002,"message":"no such session"}}"#,
    );
    assert_eq!(events, vec![AcpEvent::Notice(RESUME_NOTICE.into())]);
    assert_eq!(parse(&out[0])["method"], "session/new");
    let (events, _) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":3,"result":{"sessionId":"s-new"}}"#,
    );
    assert_eq!(
        events,
        vec![AcpEvent::Started {
            session: SessionId("s-new".into()),
            model: None
        }]
    );
}

#[test]
fn send_before_ready_is_held_then_prompted_once() {
    let mut c = client(None);
    c.hello();
    assert!(c.act(send("hi")).lines.is_empty());
    feed(&mut c, INIT_OK);
    let (_, out) = feed(&mut c, NEW_OK);
    let prompts: Vec<Value> = out
        .iter()
        .map(|l| parse(l))
        .filter(|v| v["method"] == "session/prompt")
        .collect();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0]["params"]["sessionId"], "s-new");
    assert_eq!(
        prompts[0]["params"]["prompt"],
        json!([{"type": "text", "text": "hi"}])
    );
    let (_, again) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s-new","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"x"}}}}"#,
    );
    assert!(again.is_empty(), "the held prompt is sent once");
}

#[test]
fn send_while_turn_runs_is_held_until_turn_done() {
    let mut c = ready();
    assert_eq!(c.act(send("one")).lines.len(), 1);
    assert!(c.act(send("two")).lines.is_empty(), "one turn at a time");
    let (_, out) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}"#,
    );
    assert_eq!(out.len(), 1);
    let v = parse(&out[0]);
    assert_eq!(v["method"], "session/prompt");
    assert_eq!(v["params"]["prompt"][0]["text"], "two");
}

#[test]
fn claude_plain_turn_fixture() {
    let mut c = client(None);
    c.hello();
    c.act(send("Reply with exactly: hello from fuxx"));
    let (events, _) = feed(&mut c, include_str!("fixtures/acp-claude-plain.jsonl"));
    insta::assert_debug_snapshot!(events);
}

#[test]
fn agy_plain_turn_fixture() {
    let mut c = client(None);
    c.hello();
    c.act(send("Reply with exactly: hello from fuxx"));
    let (events, _) = feed(&mut c, include_str!("fixtures/acp-agy-plain.jsonl"));
    insta::assert_debug_snapshot!(events);
}

#[test]
fn cancelled_turn_is_turn_done_cancelled_not_error() {
    let mut c = ready();
    c.act(send("count"));
    let (events, _) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"cancelled"}}"#,
    );
    assert_eq!(
        events,
        vec![AcpEvent::TurnDone {
            stop: StopReason::Cancelled
        }]
    );
}

#[test]
fn rpc_error_on_prompt_is_turn_failed() {
    let mut c = ready();
    c.act(send("go"));
    let (events, _) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32603,"message":"boom"}}"#,
    );
    assert_eq!(events, vec![AcpEvent::TurnFailed("boom".into())]);
}

#[test]
fn interrupt_is_session_cancel_notification() {
    let mut c = ready();
    c.act(send("go"));
    let o = c.act(AcpAction::Interrupt);
    assert_eq!(o.lines.len(), 1);
    let v = parse(&o.lines[0]);
    assert_eq!(v["method"], "session/cancel");
    assert!(v.get("id").is_none(), "a notification");
    assert_eq!(v["params"], json!({"sessionId": "s-new"}));
}

#[test]
fn interrupt_when_idle_writes_nothing() {
    assert!(ready().act(AcpAction::Interrupt).lines.is_empty());
}

fn with_images(image_capable: bool) -> Value {
    let mut c = client(None);
    c.hello();
    let init = format!(
        r#"{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":1,"agentCapabilities":{{"promptCapabilities":{{"image":{image_capable}}}}}}}}}"#
    );
    feed(&mut c, &format!("{init}\n{NEW_OK}"));
    let o = c.act(AcpAction::Send {
        text: "look".into(),
        images: vec![ImageBlock {
            mime_type: "image/png".into(),
            data: "aGk=".into(),
            path: "/tmp/fx/shot.png".into(),
        }],
    });
    parse(&o.lines[0])["params"]["prompt"].clone()
}

#[test]
fn images_go_as_blocks_only_when_the_agent_takes_them() {
    assert_eq!(
        with_images(true),
        json!([{"type": "text", "text": "look"}, {"type": "image", "mimeType": "image/png", "data": "aGk="}])
    );
    assert_eq!(
        with_images(false),
        json!([{"type": "text", "text": "look\n/tmp/fx/shot.png"}])
    );
}

#[test]
fn account_status_lines_are_dropped() {
    let mut c = ready();
    let (events, out) = feed(
        &mut c,
        "{\"jsonrpc\":\"2.0\",\"method\":\"_auth/status_update\",\"params\":{\"authStatus\":{\"account\":{\"email\":\"user@example.com\"}}}}\n\
         {\"jsonrpc\":\"2.0\",\"method\":\"auth/status_update\",\"params\":{\"state\":\"authenticated\"}}",
    );
    assert!(events.is_empty() && out.is_empty());
}
