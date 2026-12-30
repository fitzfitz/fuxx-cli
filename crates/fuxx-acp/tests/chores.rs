//! The M11av review's minors, fixed in the crate (chore after M11av): odd request ids, the protocol version, form
//! order, images without a path, prompt suggestions off, finished calls forgotten, a login asked for.

mod common;

use common::*;
use fuxx_acp::{AcpAction, AcpClient, AcpEvent, ImageBlock, OpenOptions, ToolCallId};
use serde_json::{Value, json};

#[test]
fn an_odd_request_id_is_answered_with_itself() {
    for id in [json!(null), json!(1.5), json!(18446744073709551615u64)] {
        let mut c = ready();
        let (_, out) = feed(
            &mut c,
            &json!({"jsonrpc": "2.0", "id": id, "method": "x/unknown", "params": {}}).to_string(),
        );
        assert_eq!(out.len(), 1, "{id}");
        assert_eq!(parse(&out[0])["id"], id);
        assert_eq!(parse(&out[0])["error"]["code"], -32601);
    }
}

#[test]
fn an_agent_on_another_protocol_version_doesnt_open() {
    let mut c = client(None);
    c.hello();
    let (events, out) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":2,"agentCapabilities":{}}}"#,
    );
    assert!(out.is_empty(), "no session/new");
    assert_eq!(
        events,
        [AcpEvent::Error(
            "The agent speaks protocol version 2; fuxx speaks version 1".into()
        )]
    );
}

#[test]
fn a_forms_questions_keep_the_schemas_order() {
    let mut c = ready();
    let choice = json!({"type": "string", "oneOf": [{"const": "x", "title": "X"}]});
    let ask = json!({"jsonrpc": "2.0", "id": 9, "method": "elicitation/create", "params": {"sessionId": "s-new",
        "mode": "form", "message": "m", "requestedSchema": {"type": "object", "properties": {"zeta": choice, "alpha": choice}}}});
    let (events, _) = feed(&mut c, &ask.to_string());
    let Some(AcpEvent::Question(q)) = events.last() else {
        panic!("{events:?}")
    };
    let keys: Vec<&str> = q.questions.iter().map(|q| q.key.as_str()).collect();
    assert_eq!(keys, ["zeta", "alpha"]);
}

#[test]
fn an_image_without_a_path_adds_no_blank_line() {
    let mut c = ready();
    let o = c.act(AcpAction::Send {
        text: "look".into(),
        images: vec![ImageBlock {
            mime_type: "image/png".into(),
            data: "aGk=".into(),
            path: String::new(),
        }],
        files: Vec::new(),
        tag: None,
    });
    assert_eq!(
        parse(&o.lines[0])["params"]["prompt"],
        json!([{"type": "text", "text": "look"}])
    );
}

fn client_with(suggestions: bool) -> AcpClient {
    AcpClient::new(
        &AGENT,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: None,
            branch: None,
            client_version: "0.13.16".into(),
            prompt_suggestions: suggestions,
            instructions: None,
            tools: None,
        },
    )
}

#[test]
fn prompt_suggestions_off_are_neither_asked_for_nor_passed_on() {
    let mut c = client_with(false);
    let hello = parse(&c.hello()[0]);
    assert!(
        hello["params"]["clientCapabilities"]["session"]
            .get("promptSuggestions")
            .is_none()
    );
    feed(&mut c, &format!("{INIT_OK}\n{NEW_OK}"));
    let guess = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update":
        {"sessionUpdate": "prompt_suggestions_update", "suggestions": [{"prompt": [{"type": "text", "text": "Run it"}]}]}}});
    assert!(feed(&mut c, &guess.to_string()).0.is_empty());
}

fn tool(update: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update": update}}).to_string()
}

#[test]
fn a_finished_call_is_forgotten() {
    let mut c = ready();
    feed(
        &mut c,
        &tool(
            json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "ls", "status": "completed"}),
        ),
    );
    let (events, _) = feed(
        &mut c,
        &tool(
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "pending"}),
        ),
    );
    let Some(AcpEvent::ToolUpdated(call)) = events.last() else {
        panic!("{events:?}")
    };
    assert_eq!(
        (call.id.clone(), call.title.as_str()),
        (ToolCallId("t1".into()), ""),
        "nothing of the finished call kept"
    );
}

#[test]
fn an_agent_that_needs_a_login_says_how() {
    let mut c = AcpClient::new(
        &fuxx_acp::profiles::agy::PROFILE,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: None,
            branch: None,
            client_version: "0.13.16".into(),
            prompt_suggestions: true,
            instructions: None,
            tools: None,
        },
    );
    c.hello();
    let err =
        r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32000,"message":"Authentication required"}}"#;
    let (events, _) = feed(&mut c, &format!("{INIT_OK}\n{err}"));
    assert_eq!(
        events,
        [AcpEvent::Error(
            "Antigravity isn't logged in: run `agy acp --login` in a terminal".into()
        )]
    );
}
