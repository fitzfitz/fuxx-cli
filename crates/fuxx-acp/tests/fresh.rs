//! A fresh conversation on the same connection (M11ay `/new`, `/clear`): held behind the messages before it, then
//! `session/new` with the same folder; the mode and options in force come back on the new session.

mod common;

use common::*;
use fuxx_acp::{AcpAction, AcpEvent, SessionId};
use serde_json::json;

fn methods(out: &[String]) -> Vec<String> {
    out.iter()
        .map(|l| parse(l)["method"].as_str().unwrap_or("").to_string())
        .collect()
}

fn turn_end(id: u64) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}).to_string()
}

#[test]
fn new_conversation_is_held_behind_queued_sends() {
    let mut c = ready();
    // `a` starts a turn (id 3); `b` and the new session wait behind it, in order.
    let first = c.act(send("a")).lines;
    assert_eq!(methods(&first), ["session/prompt"]);
    assert!(c.act(send("b")).lines.is_empty());
    let new = c.act(AcpAction::NewSession);
    assert!(new.lines.is_empty() && new.events.is_empty(), "held");
    // `a` ends: `b` goes (id 4), still no session/new.
    let (_, out) = feed(&mut c, &turn_end(3));
    assert_eq!(methods(&out), ["session/prompt"]);
    assert_eq!(parse(&out[0])["params"]["prompt"][0]["text"], "b");
    // `b` ends: the old conversation is cleared and a new session asked for in the same folder.
    let (events, out) = feed(&mut c, &turn_end(4));
    assert_eq!(events.last(), Some(&AcpEvent::Cleared));
    assert_eq!(methods(&out), ["session/new"]);
    assert_eq!(
        parse(&out[0])["params"],
        json!({"cwd": "/tmp/fx", "mcpServers": []})
    );
    // It opens: started under its new id; what is sent next goes to it.
    let (events, _) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":5,"result":{"sessionId":"s-2"}}"#,
    );
    assert_eq!(
        events,
        vec![AcpEvent::Started {
            session: SessionId("s-2".into()),
            model: None
        }]
    );
    let next = c.act(send("c")).lines;
    assert_eq!(parse(&next[0])["params"]["sessionId"], "s-2");
}

#[test]
fn new_conversation_waits_for_a_message_sent_while_it_opens() {
    let mut c = ready();
    let (events, out) = {
        let o = c.act(AcpAction::NewSession);
        (o.events, o.lines)
    };
    assert_eq!(events, vec![AcpEvent::Cleared], "no turn runs: at once");
    assert_eq!(methods(&out), ["session/new"]);
    // A message typed while it opens waits for the new session.
    assert!(c.act(send("hi")).lines.is_empty());
    let (_, out) = feed(
        &mut c,
        r#"{"jsonrpc":"2.0","id":3,"result":{"sessionId":"s-2"}}"#,
    );
    assert_eq!(methods(&out), ["session/prompt"]);
    assert_eq!(parse(&out[0])["params"]["sessionId"], "s-2");
}

#[test]
fn fresh_session_keeps_the_mode_in_force() {
    let mut c = client(None);
    c.hello();
    let modes = r#"{"currentModeId":"default","availableModes":[{"id":"default","name":"Default"},{"id":"plan","name":"Plan"}]}"#;
    feed(
        &mut c,
        &format!(
            "{INIT_OK}\n{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{\"sessionId\":\"s-1\",\"modes\":{modes}}}}}"
        ),
    );
    c.act(AcpAction::SetMode("plan".into()));
    feed(&mut c, r#"{"jsonrpc":"2.0","id":3,"result":{}}"#);
    c.act(AcpAction::NewSession);
    // The new session opens in the agent's default mode: Plan is asked for again.
    let (_, out) = feed(
        &mut c,
        &format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":4,\"result\":{{\"sessionId\":\"s-2\",\"modes\":{modes}}}}}"
        ),
    );
    assert_eq!(methods(&out), ["session/set_mode"]);
    assert_eq!(
        parse(&out[0])["params"],
        json!({"sessionId": "s-2", "modeId": "plan"})
    );
}

#[test]
fn compact_writes_nothing_for_an_acp_agent() {
    let mut c = ready();
    let o = c.act(AcpAction::Compact);
    assert!(o.lines.is_empty() && o.events.is_empty());
}

#[test]
fn fresh_session_keeps_a_model_chosen_from_the_models_list() {
    let mut c = client(None);
    c.hello();
    let models = |current: &str| {
        format!(
            r#"{{"currentModelId":"{current}","availableModels":[{{"modelId":"auto","name":"Auto"}},{{"modelId":"pro","name":"Pro"}}]}}"#
        )
    };
    feed(
        &mut c,
        &format!(
            "{INIT_OK}\n{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{\"sessionId\":\"s-1\",\"models\":{}}}}}",
            models("auto")
        ),
    );
    let out = c
        .act(AcpAction::SetConfig {
            option: "model".into(),
            value: "pro".into(),
        })
        .lines;
    assert_eq!(methods(&out), ["session/set_model"]);
    feed(&mut c, r#"{"jsonrpc":"2.0","id":3,"result":{}}"#);
    c.act(AcpAction::NewSession);
    // The new session opens on the agent's default: Pro is asked for again, the way it was set.
    let (_, out) = feed(
        &mut c,
        &format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":4,\"result\":{{\"sessionId\":\"s-2\",\"models\":{}}}}}",
            models("auto")
        ),
    );
    assert_eq!(methods(&out), ["session/set_model"]);
    assert_eq!(
        parse(&out[0])["params"],
        json!({"sessionId": "s-2", "modelId": "pro"})
    );
}
