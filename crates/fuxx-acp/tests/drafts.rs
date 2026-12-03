//! ACP's drafts both agents use (M11av Task 4): questions as `elicitation/create` forms, subagents as
//! `subagent_update` / `session_message`.

mod common;

use common::*;
use fuxx_acp::{
    AcpAction, AcpEvent, FormAnswer, QuestionAsk, RpcId, SessionId, StopReason, ToolCallId,
};
use serde_json::{Value, json};

/// The first question the agent asks in `fixture`, after one message.
fn question_in(fixture: &str) -> (fuxx_acp::AcpClient, QuestionAsk) {
    let mut c = client(None);
    c.hello();
    c.act(send("Ask me one multiple-choice question"));
    let (events, out) = feed(&mut c, fixture);
    assert!(
        !out.iter().any(|l| l.contains("\"action\"")),
        "fuxx waits for you"
    );
    let ask = events
        .into_iter()
        .find_map(|e| {
            if let AcpEvent::Question(q) = e {
                Some(q)
            } else {
                None
            }
        })
        .expect("a question");
    (c, ask)
}

fn answer_of(line: &str) -> Value {
    parse(line)["result"].clone()
}

#[test]
fn claude_question_fixture_is_a_question() {
    let (_, ask) = question_in(include_str!("fixtures/acp-claude-question.jsonl"));
    assert_eq!(
        ask.call,
        Some(ToolCallId("toolu_01U2qFSuVBoTKNDgLqbbuwPX".into()))
    );
    assert_eq!(ask.message, "Which greeting should main.rs print?");
    let q = &ask.questions[0];
    assert_eq!(
        (q.key.as_str(), q.title.as_str(), q.multi),
        ("question_0", "Greeting", false)
    );
    assert_eq!(q.other_key.as_deref(), Some("question_0_custom"));
    let labels: Vec<&str> = q.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(
        labels,
        ["Hello, world!", "Hi there!", "Good day!", "Welcome!"]
    );
    assert_eq!(ask.questions.len(), 1);
}

#[test]
fn agy_question_fixture_is_a_question() {
    let (_, ask) = question_in(include_str!("fixtures/acp-agy-question.jsonl"));
    let q = &ask.questions[0];
    assert_eq!(
        (q.key.as_str(), q.title.as_str()),
        ("q1", "Which greeting should main.rs print?")
    );
    assert_eq!(q.other_key.as_deref(), Some("q1_other"));
    let values: Vec<&str> = q.options.iter().map(|o| o.value.as_str()).collect();
    assert_eq!(values, ["1", "2", "3"]);
    assert_eq!(q.options[0].label, "(Recommended) Hello, world!");
}

#[test]
fn an_answer_is_accept_with_content() {
    let (mut c, ask) = question_in(include_str!("fixtures/acp-claude-question.jsonl"));
    let answers = vec![FormAnswer {
        key: "question_0".into(),
        picked: vec!["Hi there!".into()],
        other: Some("short".into()),
    }];
    let out = c
        .act(AcpAction::Answer {
            ask: ask.ask,
            answers,
        })
        .lines;
    assert_eq!(
        answer_of(&out[0]),
        json!({"action": "accept", "content": {"question_0": "Hi there!", "question_0_custom": "short"}})
    );
}

#[test]
fn skipping_declines() {
    let (mut c, ask) = question_in(include_str!("fixtures/acp-agy-question.jsonl"));
    let out = c.act(AcpAction::Skip { ask: ask.ask }).lines;
    assert_eq!(answer_of(&out[0]), json!({"action": "decline"}));
}

#[test]
fn interrupt_cancels_an_open_question() {
    let (mut c, _) = question_in(include_str!("fixtures/acp-agy-question.jsonl"));
    let out = c.act(AcpAction::Interrupt).lines;
    assert!(
        out.iter()
            .any(|l| answer_of(l) == json!({"action": "cancel"})),
        "{out:?}"
    );
}

fn elicit(params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": 9, "method": "elicitation/create", "params": params}).to_string()
}

const CANT_SHOW: &str = "The agent asked something fuxx can't show";

#[test]
fn a_form_fuxx_cant_draw_is_declined_at_once_with_a_notice() {
    for params in [
        json!({"sessionId": "s-new", "mode": "url", "message": "Sign in", "url": "https://example.com"}),
        json!({"sessionId": "s-new", "mode": "form", "message": "How many?",
               "requestedSchema": {"type": "object", "properties": {"n": {"type": "number"}}}}),
    ] {
        let mut c = ready();
        let (events, out) = feed(&mut c, &elicit(params));
        assert_eq!(events, vec![AcpEvent::Notice(CANT_SHOW.into())]);
        assert_eq!(answer_of(&out[0]), json!({"action": "decline"}));
    }
}

#[test]
fn a_multiple_choice_answers_a_list() {
    let mut c = ready();
    let params = json!({"sessionId": "s-new", "mode": "form", "message": "Which?", "requestedSchema": {"type": "object",
        "properties": {"q": {"type": "array", "title": "Pick", "items": {"type": "string", "enum": ["a", "b", "c"]}}}}});
    let (events, _) = feed(&mut c, &elicit(params));
    let Some(AcpEvent::Question(ask)) = events.last() else {
        panic!("{events:?}")
    };
    assert!(ask.questions[0].multi);
    let answers = vec![FormAnswer {
        key: "q".into(),
        picked: vec!["a".into(), "c".into()],
        other: None,
    }];
    let out = c
        .act(AcpAction::Answer {
            ask: RpcId::Num(9.into()),
            answers,
        })
        .lines;
    assert_eq!(
        answer_of(&out[0]),
        json!({"action": "accept", "content": {"q": ["a", "c"]}})
    );
}

/// The subagent lines of the Claude rich fixture, fed to an open session.
fn subagent_events() -> Vec<AcpEvent> {
    let lines: Vec<&str> = include_str!("fixtures/acp-claude-rich.jsonl")
        .lines()
        .filter(|l| l.contains("subagent_update") || l.contains("session_message"))
        .collect();
    let mut c = client(None);
    c.hello();
    let new =
        r#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"8fc368df-9f5b-4c68-a7e4-234f63e85576"}}"#;
    feed(&mut c, &format!("{INIT_OK}\n{new}"));
    feed(&mut c, &lines.join("\n")).0
}

#[test]
fn claude_subagent_fixture_starts_tasks_and_ends_one_lane() {
    let lane = SessionId("aeae3593293aede09".into());
    let events = subagent_events();
    assert_eq!(
        events[0],
        AcpEvent::SubagentStarted {
            lane: lane.clone(),
            title: "Count lines in README.md".into(),
            kind: "general-purpose".into(),
            cancel: true
        }
    );
    let tasks: Vec<&AcpEvent> = events
        .iter()
        .filter(|e| matches!(e, AcpEvent::SubagentTask { .. }))
        .collect();
    assert_eq!(tasks.len(), 1, "the task once");
    assert!(
        matches!(tasks[0], AcpEvent::SubagentTask { text, .. } if text.starts_with("Count the lines"))
    );
    assert!(events.contains(&AcpEvent::SubagentEnded {
        lane: lane.clone(),
        stop: StopReason::EndTurn
    }));
    assert!(events.iter().any(
        |e| matches!(e, AcpEvent::SubagentReply { text, .. } if text.starts_with("README.md has 3 lines"))
    ));
}

#[test]
fn a_subagent_running_again_is_resumed() {
    let mut c = ready();
    let up = |state: Value| {
        json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update":
            {"sessionUpdate": "subagent_update", "sessionId": "child", "title": "T", "description": "k", "state": state}}})
        .to_string()
    };
    feed(&mut c, &up(json!({"state": "running"})));
    feed(
        &mut c,
        &up(json!({"state": "idle", "stopReason": "end_turn"})),
    );
    let (events, _) = feed(&mut c, &up(json!({"state": "running"})));
    assert_eq!(
        events,
        vec![AcpEvent::SubagentResumed {
            lane: SessionId("child".into())
        }]
    );
}

#[test]
fn stopping_a_subagent_cancels_its_own_session() {
    let mut c = ready();
    let out = c
        .act(AcpAction::StopSubagent {
            lane: SessionId("child".into()),
        })
        .lines;
    let v = parse(&out[0]);
    assert_eq!(v["method"], "session/cancel");
    assert_eq!(v["params"], json!({"sessionId": "child"}));
}
