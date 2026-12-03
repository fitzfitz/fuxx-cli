//! The final review's fixes in the crate (M11av): updates routed by their session (a subagent's own updates stay in
//! its lane: C1), each setting's outcome reported (C2), a session that can't open failing its messages (I2).

mod common;

use common::*;
use fuxx_acp::{AcpAction, AcpEvent, Applied, SessionId};
use serde_json::json;

const MAIN: &str = "8fc368df-9f5b-4c68-a7e4-234f63e85576";
const CHILD: &str = "aeae3593293aede09";

/// The rich fixture's subagent part: its lane lines and every update the child session sent itself.
fn child_part() -> String {
    include_str!("fixtures/acp-claude-rich.jsonl")
        .lines()
        .filter(|l| {
            l.contains("subagent_update") || l.contains("session_message") || l.contains(CHILD)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_childs_own_updates_stay_in_its_lane() {
    let mut c = ready_as(&AGENT, MAIN);
    let (events, _) = feed(&mut c, &child_part());
    let child = Some(SessionId(CHILD.into()));
    assert!(
        !events.iter().any(|e| matches!(
            e,
            AcpEvent::TextDelta { lane: None, .. } | AcpEvent::MessageDone { lane: None, .. }
        )),
        "nothing of the child's reads as the main agent's: {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AcpEvent::MessageDone { lane, text, .. }
        if *lane == child && text.starts_with("README.md has 3 lines")))
    );
    assert!(
        !events.iter().any(|e| matches!(
            e,
            AcpEvent::Catalog(_) | AcpEvent::Usage { .. } | AcpEvent::Mode(_)
        )),
        "a child's menus, usage and mode aren't the tab's"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AcpEvent::ToolStarted(call) if call.parent == child)),
        "its calls in its lane"
    );
}

#[test]
fn a_mode_change_reports_its_outcome() {
    let mut c = ready();
    c.act(AcpAction::SetMode("plan".into()));
    let (events, _) = feed(&mut c, r#"{"jsonrpc":"2.0","id":3,"result":{}}"#);
    assert_eq!(
        events[0],
        AcpEvent::Applied {
            setting: Applied::Mode,
            value: "plan".into(),
            refused: None
        }
    );
}

#[test]
fn a_refused_setting_says_why() {
    let mut c = ready();
    c.act(AcpAction::SetConfig {
        option: "model".into(),
        value: "nope".into(),
    });
    let (events, _) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32602,"message":"unknown model"}}"#,
    );
    assert_eq!(
        events,
        [AcpEvent::Applied {
            setting: Applied::Config("model".into()),
            value: "nope".into(),
            refused: Some("unknown model".into())
        }]
    );
}

#[test]
fn a_session_that_cant_open_fails_its_messages() {
    let mut c = client(None);
    c.hello();
    c.act(send("held"));
    let (events, _) = feed(
        &mut c,
        &format!(
            "{INIT_OK}\n{}",
            json!({"jsonrpc": "2.0", "id": 2,
        "error": {"code": -32000, "message": "Authentication required"}})
        ),
    );
    assert_eq!(
        events,
        [
            AcpEvent::Error("Authentication required".into()),
            AcpEvent::TurnFailed("Authentication required".into())
        ]
    );
    let later = c.act(send("later"));
    assert!(later.lines.is_empty());
    assert_eq!(
        later.events,
        [AcpEvent::TurnFailed("Authentication required".into())]
    );
}

#[test]
fn a_question_with_no_title_has_none() {
    let mut c = ready();
    let ask = json!({"jsonrpc": "2.0", "id": 9, "method": "elicitation/create", "params": {"sessionId": "s-new",
        "mode": "form", "message": "Please answer", "requestedSchema": {"type": "object", "properties": {
            "question_1": {"type": "string", "description": "Which colour?", "oneOf": [{"const": "red", "title": "Red"}]}}}}});
    let (events, _) = feed(&mut c, &ask.to_string());
    let Some(AcpEvent::Question(q)) = events.last() else {
        panic!("{events:?}")
    };
    assert_eq!(
        (
            q.questions[0].title.as_str(),
            q.questions[0].description.as_deref()
        ),
        ("", Some("Which colour?"))
    );
}
