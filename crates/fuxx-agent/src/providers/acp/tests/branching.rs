//! Rewind and Fork in Native tabs: a branch's start, your messages named where they can be cut, and where one sits.

use super::{decode, method, start, translator, update};
use crate::agent_conversation::{Conversation, Item};
use crate::providers::{Action, Branch, BranchPoint, Branching, Event, Past, by_name};
use serde_json::{Value, json};
use std::path::Path;

const INIT_FORK: &str = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{\"loadSession\":true,\"sessionCapabilities\":{\"fork\":{}}}}}";
const NEW: &str = "{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"sessionId\":\"s-new\"}}";
const CLAUDE: &str = "claude+acp";

fn send(id: &str) -> Action {
    Action::Send {
        text: "hello".into(),
        images: Vec::new(),
        id: Some(id.into()),
        files: Vec::new(),
    }
}

fn branch(from: &str, at: Option<&str>) -> crate::providers::Start {
    crate::providers::Start {
        branch: Some(Branch {
            from: from.into(),
            at: at.map(String::from),
        }),
        ..start(None)
    }
}

fn cursor(id: &str, anchor: Value) -> String {
    update(
        json!({"sessionUpdate": "cursor_update", "cursorId": id, "capabilities": {"fork": {}}, "anchor": anchor}),
    )
}

fn named(events: &[Event]) -> Vec<(String, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::MessageNamed { message, id } => Some((message.clone(), id.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn only_claude_goes_back_in_a_native_tab_and_leaves_files_alone() {
    assert_eq!(
        by_name(CLAUDE).unwrap().branching(),
        Branching {
            rewind: true,
            fork: true,
            files: false
        }
    );
    assert!(by_name(CLAUDE).unwrap().fresh_message_id().is_some());
    for id in ["agy+acp", "codex", "opencode", "gemini"] {
        let p = by_name(id).unwrap();
        assert!(!p.branching().any(), "{id}");
        assert_eq!(p.fresh_message_id(), None, "{id}");
    }
}

#[test]
fn a_branch_forks_at_its_place_and_a_cut_first_message_starts_fresh() {
    let mut t = translator(CLAUDE, &branch("s-old", Some("before:u2")));
    let (_, out) = decode(&mut t, INIT_FORK);
    assert_eq!(method(&out[0]), "session/fork");
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["params"]["sessionId"], "s-old");
    assert_eq!(v["params"]["cursorId"], "before:u2");

    let mut t = translator(CLAUDE, &branch("s-old", None));
    let (_, out) = decode(&mut t, INIT_FORK);
    assert_eq!(method(&out[0]), "session/new");
}

#[test]
fn a_refused_branch_is_said_as_one() {
    let mut t = translator(CLAUDE, &branch("s-old", Some("before:u2")));
    t.encode(&send("m1"));
    decode(&mut t, INIT_FORK);
    let refusal =
        r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32602,"message":"Invalid params: gone"}}"#;
    let (events, out) = decode(&mut t, refusal);
    assert_eq!(
        events,
        [Event::BranchRefused("Invalid params: gone".into())]
    );
    assert!(out.is_empty());
}

#[test]
fn a_sent_message_is_named_by_its_conversation_and_its_place() {
    let mut t = translator(CLAUDE, &start(None));
    decode(&mut t, &format!("{INIT_FORK}\n{NEW}"));
    t.encode(&send("m1"));
    assert_eq!(named(&t.take_events()), [("m1".into(), "s-new/".into())]);
    decode(
        &mut t,
        r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}"#,
    );
    t.encode(&send("m2"));
    let after = json!({"type": "agent_message", "messageId": "a1", "position": "after"});
    let (events, _) = decode(&mut t, &cursor("before:u2", after));
    assert_eq!(named(&events), [("m2".into(), "s-new/before:u2".into())]);
}

#[test]
fn a_named_message_can_be_branched_from() {
    let mut c = Conversation::new();
    c.you_as("one".into(), Vec::new(), Some("m1".into()));
    c.you_as("two".into(), Vec::new(), Some("m2".into()));
    c.apply(Event::MessageNamed {
        message: "m1".into(),
        id: "s/".into(),
    });
    assert!(matches!(&c.items()[0], Item::You { id: Some(id), taken: true, .. } if id == "s/"));
    assert!(
        matches!(&c.items()[1], Item::You { id: Some(id), taken: false, .. } if id == "m2"),
        "not known yet: not offered"
    );
}

fn said(id: &str, text: &str) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-old", "update":
        {"sessionUpdate": "user_message_chunk", "messageId": id, "content": {"type": "text", "text": text}}}})
    .to_string()
}

/// A resumed chat: only a message with a known place has an id, and never the wire's own.
#[test]
fn a_resumed_history_is_named_where_it_can_be_cut() {
    let mut t = translator(CLAUDE, &start(Some("s-old")));
    let place = json!({"type": "user_message", "messageId": "u2", "position": "before"});
    let lines = [
        INIT_FORK.to_string(),
        said("u1", "one"),
        said("u2", "two"),
        // The same message's second piece: it can't be cut in the middle.
        said("u2", "and more"),
        cursor("before:u2", place),
        said("u3", "/model"),
        r#"{"jsonrpc":"2.0","id":2,"result":{}}"#.to_string(),
    ];
    let (events, _) = decode(&mut t, &lines.join("\n"));
    let Some(Event::History(past)) = events.first() else {
        panic!("{events:?}");
    };
    let ids: Vec<(&str, Option<&str>)> = past
        .iter()
        .filter_map(|p| match p {
            Past::You { text, id } => Some((text.as_str(), id.as_deref())),
            _ => None,
        })
        .collect();
    assert_eq!(
        ids,
        [
            ("one", Some("s-old/")),
            ("two", Some("s-old/before:u2")),
            ("and more", None),
            ("/model", None)
        ]
    );
}

/// Review Focus 1: a message kept by a rewind names the conversation it came from, not the one the tab is on now.
#[test]
fn a_messages_place_is_read_from_its_id() {
    let p = by_name(CLAUDE).unwrap();
    let now = start(Some("s-fork"));
    let at = |id: &str| p.branch_point(Path::new("/nowhere"), &now, id);
    assert_eq!(
        at("s-old/before:u2"),
        Ok(BranchPoint {
            message: "s-old/before:u2".into(),
            parent: Some("before:u2".into()),
            from: Some("s-old".into()),
        })
    );
    assert_eq!(at("s-old/").map(|b| b.parent), Ok(None));
    assert!(at("m1").is_err());
    assert!(at("/before:u2").is_err());
    let agy = by_name("agy+acp").unwrap();
    assert!(
        agy.branch_point(Path::new("/nowhere"), &now, "s-old/before:u2")
            .is_err()
    );
}

/// agy forks, but the whole conversation only (seen live, 1.6.6): fuxx offers nothing there, so nothing is named.
#[test]
fn an_agent_fuxx_never_branches_names_nothing() {
    let mut t = translator("agy+acp", &start(None));
    decode(&mut t, &format!("{INIT_FORK}\n{NEW}"));
    t.encode(&send("m1"));
    assert_eq!(named(&t.take_events()), []);

    let mut t = translator("agy+acp", &start(Some("s-old")));
    let lines = [
        INIT_FORK.to_string(),
        said("u1", "one"),
        r#"{"jsonrpc":"2.0","id":2,"result":{}}"#.to_string(),
    ];
    let (events, _) = decode(&mut t, &lines.join("\n"));
    let one = Past::You {
        text: "one".into(),
        id: None,
    };
    assert_eq!(events.first(), Some(&Event::History(vec![one])));
}

/// A branch before the first message that can't open is a refused branch, not an error under a cut chat.
#[test]
fn a_cut_first_message_that_cannot_start_is_refused() {
    let mut t = translator(CLAUDE, &branch("s-old", None));
    decode(&mut t, INIT_FORK);
    let refusal = r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32603,"message":"boom"}}"#;
    let (events, _) = decode(&mut t, refusal);
    assert!(
        matches!(&events[..], [Event::BranchRefused(_)]),
        "{events:?}"
    );
}
