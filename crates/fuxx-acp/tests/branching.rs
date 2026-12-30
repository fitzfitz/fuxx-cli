//! Rewind and Fork over the protocol: a session opened as a branch of another (`session/fork` at a cursor), and where
//! each of your messages can be cut. Cursors as `claude-agent-acp` 0.120.1 announced them on 2026-12-30.

mod common;

use common::*;
use fuxx_acp::profiles::claude;
use fuxx_acp::{AcpAction, AcpClient, AcpEvent, BranchAt, OpenOptions, SessionId};
use serde_json::{Value, json};

const INIT_FORK: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true,"sessionCapabilities":{"fork":{}}}}}"#;
const FORKED: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s-fork"}}"#;
const NO_CURSOR: &str = r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32602,"message":"Invalid params: no such cursor"}}"#;

/// `branch`: a session and a cursor ("": before its first message).
fn open(resume: Option<&str>, branch: Option<(&str, &str)>) -> AcpClient {
    let mut c = AcpClient::new(
        &claude::PROFILE,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: resume.map(|s| SessionId(s.into())),
            branch: branch.map(|(session, cursor)| BranchAt {
                session: SessionId(session.into()),
                cursor: (!cursor.is_empty()).then(|| cursor.into()),
            }),
            client_version: "0.13.16".into(),
            prompt_suggestions: true,
            instructions: None,
            tools: None,
        },
    );
    c.hello();
    c
}

fn tagged(text: &str, tag: &str) -> AcpAction {
    AcpAction::Send {
        text: text.into(),
        images: Vec::new(),
        files: Vec::new(),
        tag: Some(tag.into()),
    }
}

fn update(session: &str, update: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}})
        .to_string()
}

fn cursor(session: &str, id: &str, anchor: Value) -> String {
    update(
        session,
        json!({"sessionUpdate": "cursor_update", "cursorId": id, "capabilities": {"fork": {}}, "anchor": anchor}),
    )
}

/// A cursor as it comes live: after the last thing the client holds.
fn live(session: &str, id: &str) -> String {
    cursor(
        session,
        id,
        json!({"type": "agent_message", "messageId": "m1", "position": "after"}),
    )
}

fn turn_end(id: u64) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}).to_string()
}

fn cut(message: &str, session: &str, cursor: Option<&str>) -> AcpEvent {
    AcpEvent::Cut {
        message: message.into(),
        session: SessionId(session.into()),
        cursor: cursor.map(String::from),
    }
}

fn cuts(events: &[AcpEvent]) -> Vec<AcpEvent> {
    events
        .iter()
        .filter(|e| matches!(e, AcpEvent::Cut { .. }))
        .cloned()
        .collect()
}

fn methods(out: &[String]) -> Vec<String> {
    out.iter()
        .map(|l| parse(l)["method"].as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn hello_asks_for_cursors() {
    let v = parse(&client(None).hello()[0]);
    assert_eq!(
        v["params"]["clientCapabilities"]["session"]["cursors"],
        json!({})
    );
}

#[test]
fn a_branch_opens_with_a_fork_at_its_cursor() {
    let mut c = open(None, Some(("s-old", "before:u2")));
    let (_, out) = feed(&mut c, INIT_FORK);
    assert_eq!(methods(&out), ["session/fork"]);
    let params = &parse(&out[0])["params"];
    assert_eq!(params["sessionId"], "s-old");
    assert_eq!(params["cursorId"], "before:u2");
    assert_eq!(params["cwd"], "/tmp/fx");
    assert_eq!(params["mcpServers"], json!([]));
    assert!(
        params["_meta"]["claudeCode"].is_object(),
        "opened as any session of its agent"
    );
}

#[test]
fn a_branch_starts_under_its_own_session_and_what_was_held_goes() {
    let mut c = open(None, Some(("s-old", "before:u2")));
    c.act(AcpAction::SetMode("plan".into()));
    c.act(tagged("instead", "t1"));
    feed(&mut c, INIT_FORK);
    let (events, out) = feed(&mut c, FORKED);
    assert_eq!(
        events,
        [
            AcpEvent::Started {
                session: SessionId("s-fork".into()),
                model: None
            },
            cut("t1", "s-old", Some("before:u2")),
        ]
    );
    assert_eq!(methods(&out), ["session/set_mode", "session/prompt"]);
    assert_eq!(parse(&out[1])["params"]["sessionId"], "s-fork");
}

#[test]
fn a_refused_branch_never_becomes_a_new_session() {
    let mut c = open(None, Some(("s-old", "before:gone")));
    c.act(tagged("instead", "t1"));
    feed(&mut c, INIT_FORK);
    let (events, out) = feed(&mut c, NO_CURSOR);
    assert!(out.is_empty(), "no session/new: {out:?}");
    assert!(
        matches!(&events[..], [AcpEvent::BranchRefused(why)] if why.contains("no such cursor")),
        "{events:?}"
    );
}

/// Before the first message there is nothing to keep: a new session, of an agent that can't fork too.
#[test]
fn a_branch_before_the_first_message_is_a_new_session() {
    for init in [INIT_FORK, INIT_OK] {
        let mut c = open(None, Some(("s-old", "")));
        let (_, out) = feed(&mut c, init);
        assert_eq!(methods(&out), ["session/new"]);
    }
    let mut c = open(None, Some(("s-old", "")));
    feed(&mut c, &format!("{INIT_FORK}\n{NEW_OK}"));
    let first = c.act(tagged("one", "t1"));
    assert_eq!(cuts(&first.events), [cut("t1", "s-new", None)]);
}

/// However it fails to open (not logged in, a version fuxx can't speak), a branch is refused as one: the app goes back.
#[test]
fn a_branch_that_cannot_open_is_refused_however_it_fails() {
    let no_init = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32603,"message":"boom"}}"#;
    let version = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":9}}"#;
    let no_new = r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32603,"message":"boom"}}"#;
    for (at, lines) in [
        ("before:u2", no_init.to_string()),
        ("before:u2", version.to_string()),
        ("", no_init.to_string()),
        ("", format!("{INIT_FORK}\n{no_new}")),
    ] {
        let mut c = open(None, Some(("s-old", at)));
        c.act(tagged("instead", "t1"));
        let (events, _) = feed(&mut c, &lines);
        assert!(
            matches!(&events[..], [AcpEvent::BranchRefused(_)]),
            "{at:?} {lines}: {events:?}"
        );
    }
}

/// A fresh conversation asked for later is no branch: its failure is an error, as anywhere.
#[test]
fn a_fresh_conversation_after_a_branch_fails_as_itself() {
    let mut c = open(None, Some(("s-old", "before:u2")));
    feed(&mut c, &format!("{INIT_FORK}\n{FORKED}"));
    c.act(AcpAction::NewSession);
    let (events, _) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32603,"message":"boom"}}"#,
    );
    assert!(matches!(&events[..], [AcpEvent::Error(_)]), "{events:?}");
}

#[test]
fn an_agent_that_cannot_fork_refuses_the_branch() {
    let mut c = open(None, Some(("s-old", "before:u2")));
    let (events, out) = feed(&mut c, INIT_OK);
    assert!(out.is_empty());
    assert!(matches!(&events[..], [AcpEvent::BranchRefused(_)]));
}

#[test]
fn the_first_message_is_cut_at_nothing_and_a_later_one_at_its_cursor() {
    let mut c = open(None, None);
    feed(&mut c, &format!("{INIT_FORK}\n{NEW_OK}"));
    let first = c.act(tagged("one", "t1"));
    assert_eq!(cuts(&first.events), [cut("t1", "s-new", None)]);
    let (events, _) = feed(
        &mut c,
        &format!("{}\n{}", live("s-new", "after:e1"), turn_end(3)),
    );
    assert_eq!(
        cuts(&events),
        [],
        "the end cursor is after the message, not before it"
    );
    let second = c.act(tagged("two", "t2"));
    assert_eq!(cuts(&second.events), [], "not known yet");
    let (events, _) = feed(&mut c, &live("s-new", "before:u2"));
    assert_eq!(cuts(&events), [cut("t2", "s-new", Some("before:u2"))]);
}

/// Review Focus 2: the message whose turn runs, not the newest one said.
#[test]
fn a_cursor_names_the_message_whose_turn_runs() {
    let mut c = open(None, None);
    feed(&mut c, &format!("{INIT_FORK}\n{NEW_OK}"));
    c.act(tagged("one", "t1"));
    c.act(tagged("two", "t2"));
    c.act(tagged("three", "t3"));
    feed(&mut c, &turn_end(3));
    let (events, _) = feed(&mut c, &live("s-new", "before:u2"));
    assert_eq!(cuts(&events), [cut("t2", "s-new", Some("before:u2"))]);
}

/// Review Focus 4: a turn that says nothing (stopped at once) ends with the end cursor alone.
#[test]
fn an_end_cursor_names_no_message() {
    let mut c = open(None, None);
    feed(&mut c, &format!("{INIT_FORK}\n{NEW_OK}"));
    c.act(tagged("one", "t1"));
    feed(&mut c, &turn_end(3));
    c.act(tagged("two", "t2"));
    let (events, _) = feed(&mut c, &live("s-new", "after:e2"));
    assert_eq!(cuts(&events), []);
}

fn said(id: &str, text: &str) -> String {
    update(
        "s-old",
        json!({"sessionUpdate": "user_message_chunk", "messageId": id, "content": {"type": "text", "text": text}}),
    )
}

fn before(id: &str) -> String {
    cursor(
        "s-old",
        &format!("before:{id}"),
        json!({"type": "user_message", "messageId": id, "position": "before"}),
    )
}

#[test]
fn a_replay_says_where_each_message_can_be_cut() {
    let mut c = open(Some("s-old"), None);
    feed(&mut c, INIT_FORK);
    // Beside its message, on either side; a command (`u4`) gets none.
    let lines = [
        said("u1", "one"),
        said("u2", "two"),
        before("u2"),
        before("u3"),
        said("u3", "three"),
        said("u4", "/model"),
    ];
    let (events, _) = feed(&mut c, &lines.join("\n"));
    assert_eq!(
        cuts(&events),
        [
            cut("u1", "s-old", None),
            cut("u2", "s-old", Some("before:u2")),
            cut("u3", "s-old", Some("before:u3")),
        ]
    );
    assert!(events.contains(&AcpEvent::PastUser {
        text: "two".into(),
        id: Some("u2".into())
    }));
}

#[test]
fn after_a_load_the_next_message_is_not_the_first() {
    let mut c = open(Some("s-old"), None);
    feed(
        &mut c,
        &format!("{INIT_FORK}\n{}", r#"{"jsonrpc":"2.0","id":2,"result":{}}"#),
    );
    assert_eq!(cuts(&c.act(tagged("more", "t1")).events), []);
}

#[test]
fn a_fresh_conversation_has_a_first_message_again() {
    let mut c = open(None, None);
    feed(&mut c, &format!("{INIT_FORK}\n{NEW_OK}"));
    c.act(tagged("one", "t1"));
    feed(&mut c, &turn_end(3));
    c.act(AcpAction::NewSession);
    c.act(tagged("again", "t2"));
    let (events, _) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":4,"result":{"sessionId":"s-2"}}"#,
    );
    assert_eq!(cuts(&events), [cut("t2", "s-2", None)]);
}

/// The agent gives a branch's first message no cursor (seen live: it has reported nothing yet to put one beside). What
/// came before that message is the branch itself: the same place in the conversation it left.
#[test]
fn a_branchs_first_message_is_cut_where_the_branch_was() {
    let mut c = open(None, Some(("s-old", "before:u2")));
    feed(&mut c, &format!("{INIT_FORK}\n{FORKED}"));
    let first = c.act(tagged("instead", "t1"));
    assert_eq!(cuts(&first.events), [cut("t1", "s-old", Some("before:u2"))]);
    feed(&mut c, &turn_end(3));
    assert_eq!(cuts(&c.act(tagged("more", "t2")).events), []);
    let (events, _) = feed(&mut c, &live("s-fork", "before:v2"));
    assert_eq!(cuts(&events), [cut("t2", "s-fork", Some("before:v2"))]);
}
