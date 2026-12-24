//! The Gateway's rules without a socket: hello → identify (or resume) → heartbeats on Discord's interval; a missed
//! ack, Discord's reconnect and invalid session, and each close code.

use super::*;
use crate::{ChatKind, RemoteError, Token};
use serde_json::{Value, json};

const SECRET: &str = "MTEx.GaBcDe.abcdefghijklmnopqrstuvwxyz0123456789ABCD";

fn gateway() -> Gateway {
    Gateway::new(
        Token::parse(ChatKind::Discord, SECRET).expect("a token"),
        0.5,
    )
}

fn hello(interval: u64) -> String {
    json!({"op": 10, "d": {"heartbeat_interval": interval}, "s": null, "t": null}).to_string()
}

fn dispatch(name: &str, seq: u64, d: Value) -> String {
    json!({"op": 0, "d": d, "s": seq, "t": name}).to_string()
}

fn ready(seq: u64) -> String {
    dispatch(
        "READY",
        seq,
        json!({
            "v": 10,
            "user": {"id": "111", "username": "fuxx-bot", "bot": true},
            "guilds": [{"id": "2001", "unavailable": true}],
            "session_id": "session-1",
            "resume_gateway_url": "wss://resume.example.test",
        }),
    )
}

/// What each `Send` says, as JSON.
fn sent(dos: &[GwDo]) -> Vec<Value> {
    dos.iter()
        .filter_map(|d| match d {
            GwDo::Send(text) => Some(serde_json::from_str(text).expect("JSON")),
            _ => None,
        })
        .collect()
}

/// A gateway past hello and identify at `now` 0 (first heartbeat at 20625 ms).
fn connected() -> Gateway {
    let mut gw = gateway();
    assert!(gw.opened(0).is_empty());
    assert_eq!(sent(&gw.frame(&hello(41_250), 0))[0]["op"], 2);
    gw
}

#[test]
fn hello_then_identify_then_heartbeats() {
    let mut gw = connected();
    assert!(gw.tick(20_624).is_empty());
    assert_eq!(sent(&gw.tick(20_625)), [json!({"op": 1, "d": null})]);
    assert!(gw.tick(20_626).is_empty(), "one heartbeat per interval");
    assert!(gw.frame(&json!({"op": 11}).to_string(), 20_700).is_empty());
    let got = gw.frame(&ready(5), 21_000);
    assert_eq!(
        got,
        [GwDo::Event(GwEvent::Ready {
            fresh: true,
            user: 111,
            guilds: vec![2001],
        })]
    );
    assert!(gw.tick(61_874).is_empty());
    assert_eq!(sent(&gw.tick(61_875)), [json!({"op": 1, "d": 5})]);
}

#[test]
fn identify_carries_the_intents() {
    let mut gw = gateway();
    gw.opened(0);
    let identify = &sent(&gw.frame(&hello(41_250), 0))[0];
    assert_eq!(
        *identify,
        json!({"op": 2, "d": {
            "token": SECRET,
            "intents": 33_283,
            "properties": {"os": "macos", "browser": "fuxx", "device": "fuxx"},
        }})
    );
}

#[test]
fn a_missed_ack_reconnects_and_resumes() {
    let mut gw = connected();
    gw.frame(&ready(3), 100);
    assert_eq!(sent(&gw.tick(20_625)).len(), 1);
    assert_eq!(gw.tick(61_875), [GwDo::Reconnect { resume: true }]);
    assert_eq!(gw.url(), "wss://resume.example.test/?v=10&encoding=json");
}

#[test]
fn reconnect_and_invalid_session() {
    let mut gw = connected();
    assert_eq!(
        sent(&gw.frame(&json!({"op": 1, "d": null}).to_string(), 50)),
        [json!({"op": 1, "d": null})],
        "Discord asking for a heartbeat gets one now"
    );
    let op = |op: u8, d: Value| json!({"op": op, "d": d}).to_string();
    assert_eq!(
        gw.frame(&op(7, Value::Null), 60),
        [GwDo::Reconnect { resume: true }]
    );
    assert_eq!(
        gw.frame(&op(9, json!(true)), 70),
        [GwDo::Reconnect { resume: true }]
    );
    assert_eq!(
        gw.frame(&op(9, json!(false)), 80),
        [GwDo::Reconnect { resume: false }]
    );
}

#[test]
fn close_codes() {
    let api = |code: u16| match gateway().closed(Some(code)).as_slice() {
        [GwDo::Stop(RemoteError::Api { code: c, .. })] => *c == code,
        _ => false,
    };
    assert_eq!(
        gateway().closed(Some(4004)),
        [GwDo::Stop(RemoteError::TokenRevoked)]
    );
    assert_eq!(
        gateway().closed(Some(4014)),
        [GwDo::Stop(RemoteError::IntentsOff)]
    );
    assert!((4010..=4013).all(api));
    for code in [4007, 4009] {
        assert_eq!(
            gateway().closed(Some(code)),
            [GwDo::Reconnect { resume: false }],
            "{code}"
        );
    }
    for code in [Some(1000), Some(1001), Some(4000), Some(4008), None] {
        assert_eq!(
            gateway().closed(code),
            [GwDo::Reconnect { resume: true }],
            "{code:?}"
        );
    }
}

#[test]
fn resume_uses_the_resume_url_and_seq() {
    let mut gw = gateway();
    assert_eq!(gw.url(), "wss://gateway.discord.gg/?v=10&encoding=json");
    gw.opened(0);
    gw.frame(&hello(41_250), 0);
    gw.frame(&ready(7), 10);
    gw.frame(&dispatch("MESSAGE_CREATE", 8, json!({"id": "1"})), 20);
    assert_eq!(gw.closed(Some(1001)), [GwDo::Reconnect { resume: true }]);
    assert_eq!(gw.url(), "wss://resume.example.test/?v=10&encoding=json");
    gw.opened(1_000);
    assert_eq!(
        sent(&gw.frame(&hello(41_250), 1_000)),
        [json!({"op": 6, "d": {"token": SECRET, "session_id": "session-1", "seq": 8}})]
    );
    assert_eq!(
        gw.frame(&dispatch("RESUMED", 9, Value::Null), 1_100),
        [GwDo::Event(GwEvent::Resumed)]
    );
    // A session Discord won't resume: back to the default URL and a fresh identify.
    assert_eq!(gw.closed(Some(4009)), [GwDo::Reconnect { resume: false }]);
    assert_eq!(gw.url(), "wss://gateway.discord.gg/?v=10&encoding=json");
    gw.opened(2_000);
    assert_eq!(sent(&gw.frame(&hello(41_250), 2_000))[0]["op"], 2);
}

#[test]
fn other_dispatches_pass_through() {
    let mut gw = connected();
    let data = json!({"id": "9", "content": "hi"});
    assert_eq!(
        gw.frame(&dispatch("MESSAGE_CREATE", 2, data.clone()), 10),
        [GwDo::Event(GwEvent::Dispatch {
            name: "MESSAGE_CREATE".into(),
            data,
        })]
    );
    assert!(gw.frame("not json", 11).is_empty());
}

#[test]
fn debug_hides_the_token() {
    let mut gw = gateway();
    gw.opened(0);
    let identify = gw.frame(&hello(41_250), 0);
    for shown in [format!("{gw:?}"), format!("{identify:?}")] {
        assert!(!shown.contains("GaBcDe"), "{shown}");
    }
}
