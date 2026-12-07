//! A fresh session after the first (the chore after M11ay): a choice made while it opens wins over the kept one, and
//! the old conversation's subagents still running are stopped.

mod common;

use common::*;
use fuxx_acp::{AcpAction, AcpEvent, SessionId};

fn methods(out: &[String]) -> Vec<String> {
    out.iter()
        .map(|l| parse(l)["method"].as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn a_choice_made_while_the_fresh_session_opens_wins() {
    let mut c = client(None);
    c.hello();
    let modes = r#"{"currentModeId":"default","availableModes":[{"id":"default","name":"Default"},{"id":"plan","name":"Plan"},{"id":"accept","name":"Accept"}]}"#;
    feed(
        &mut c,
        &format!(
            "{INIT_OK}\n{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{\"sessionId\":\"s-1\",\"modes\":{modes}}}}}"
        ),
    );
    c.act(AcpAction::SetMode("plan".into()));
    feed(&mut c, r#"{"jsonrpc":"2.0","id":3,"result":{}}"#);
    c.act(AcpAction::NewSession);
    // Chosen while it opens: newer than the kept Plan.
    c.act(AcpAction::SetMode("accept".into()));
    let (_, out) = feed(
        &mut c,
        &format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":4,\"result\":{{\"sessionId\":\"s-2\",\"modes\":{modes}}}}}"
        ),
    );
    let asked: Vec<String> = out
        .iter()
        .filter(|l| parse(l)["method"] == "session/set_mode")
        .map(|l| {
            parse(l)["params"]["modeId"]
                .as_str()
                .unwrap_or("")
                .to_string()
        })
        .collect();
    assert_eq!(asked, ["accept"]);
}

#[test]
fn a_fresh_session_stops_the_subagents_still_running() {
    let mut c = client(None);
    c.hello();
    feed(
        &mut c,
        &format!(
            "{INIT_OK}\n{}",
            r#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s-1"}}"#
        ),
    );
    let running = r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s-1","update":{"sessionUpdate":"subagent_update","sessionId":"lane-1","title":"Count lines","description":"general-purpose","capabilities":{"cancel":{}},"state":{"state":"running"}}}}"#;
    feed(&mut c, running);
    let out = c.act(AcpAction::NewSession);
    assert_eq!(methods(&out.lines), ["session/cancel", "session/new"]);
    assert_eq!(parse(&out.lines[0])["params"]["sessionId"], "lane-1");
    assert!(
        out.events.contains(&AcpEvent::SubagentEnded {
            lane: SessionId("lane-1".into()),
            stop: fuxx_acp::StopReason::Cancelled
        }),
        "{:?}",
        out.events
    );
}
