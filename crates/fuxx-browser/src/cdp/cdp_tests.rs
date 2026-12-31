use serde_json::{Value, json};

use super::*;

fn sent(client: &mut Client) -> Vec<Value> {
    let lines = client.outgoing();
    lines
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn incoming(client: &mut Client, line: &str) -> Result<Incoming, CdpError> {
    let incoming = read(line)?;
    client.takes(&incoming).map(|()| incoming)
}

#[test]
fn a_call_is_a_line_with_its_number_and_its_session() {
    let mut client = Client::default();
    client.call(None, "Browser.getVersion", json!({}));
    let page = SessionId::new("S1");
    client.call(Some(&page), "Page.enable", json!({"a": 1}));
    assert_eq!(
        sent(&mut client),
        [
            json!({"id": 1, "method": "Browser.getVersion", "params": {}}),
            json!({"id": 2, "method": "Page.enable", "params": {"a": 1}, "sessionId": "S1"}),
        ]
    );
    assert!(client.outgoing().is_empty(), "a line is sent once");
}

#[test]
fn answers_out_of_order_reach_their_calls() {
    let mut client = Client::default();
    let first = client.call(None, "A.a", json!({}));
    let second = client.call(None, "B.b", json!({}));
    assert_eq!(
        incoming(&mut client, r#"{"id":2,"result":{"b":true}}"#),
        Ok(Incoming::Answer(second, Ok(json!({"b": true}))))
    );
    assert_eq!(
        incoming(&mut client, r#"{"id":1,"result":{}}"#),
        Ok(Incoming::Answer(first, Ok(json!({}))))
    );
}

#[test]
fn an_error_is_its_message() {
    let mut client = Client::default();
    let call = client.call(None, "A.a", json!({}));
    assert_eq!(
        incoming(
            &mut client,
            r#"{"id":1,"error":{"code":-32000,"message":"No target"}}"#
        ),
        Ok(Incoming::Answer(call, Err("No target".into())))
    );
}

#[test]
fn an_event_fuxx_does_not_know_passes() {
    let mut client = Client::default();
    let line = r#"{"method":"New.thing","params":{"x":1},"sessionId":"S9","more":[]}"#;
    assert_eq!(
        incoming(&mut client, line),
        Ok(Incoming::Event {
            on: Some(SessionId::new("S9")),
            method: "New.thing".into(),
            params: json!({"x": 1}),
        })
    );
    // One without parameters or a session, too.
    assert_eq!(
        incoming(&mut client, r#"{"method":"Bare.event"}"#),
        Ok(Incoming::Event {
            on: None,
            method: "Bare.event".into(),
            params: Value::Null,
        })
    );
}

#[test]
fn what_is_not_a_message_is_an_error() {
    let mut client = Client::default();
    assert_eq!(
        incoming(&mut client, r#"{"id":1,"resu"#),
        Err(CdpError::Unreadable)
    );
    assert_eq!(incoming(&mut client, "[]"), Err(CdpError::Unreadable));
    assert_eq!(incoming(&mut client, "{}"), Err(CdpError::Unreadable));
    assert_eq!(
        incoming(&mut client, r#"{"id":7,"result":{}}"#),
        Err(CdpError::Unasked(7))
    );
}

#[test]
fn a_dead_chrome_leaves_nobody_waiting() {
    let mut client = Client::default();
    let calls: Vec<_> = (0..3)
        .map(|_| client.call(None, "A.a", json!({})))
        .collect();
    incoming(&mut client, r#"{"id":2,"result":{}}"#).unwrap();
    assert_eq!(client.closed(), [calls[0], calls[2]]);
    assert!(client.closed().is_empty(), "each is told once");
    assert!(
        client.outgoing().is_empty(),
        "nothing goes to a Chrome that is gone"
    );
}

#[test]
fn the_door_s_answer_is_no_message_of_chrome_s() {
    let open = r#"{"door":"ws://127.0.0.1:1/x"}"#;
    assert_eq!(door(open), Some(Ok("ws://127.0.0.1:1/x".into())));
    let shut = r#"{"door":null,"error":"no port"}"#;
    assert_eq!(door(shut), Some(Err("no port".into())));
    assert_eq!(door(r#"{"id":1,"result":{"door":"x"}}"#), None);
    assert_eq!(door("{"), None);
}
