use serde_json::{Value, json};

use super::*;

const FUXX: ClientId = ClientId(1);
const TEST: ClientId = ClientId(2);

/// What the mux says to Chrome and to its clients, parsed.
fn said(outs: Vec<Out>) -> Vec<(Option<ClientId>, Value)> {
    outs.into_iter()
        .map(|out| match out {
            Out::Chrome(line) => (None, serde_json::from_str(&line).unwrap()),
            Out::Client(id, line) => (Some(id), serde_json::from_str(&line).unwrap()),
        })
        .collect()
}

/// A client whose browser session is `root`.
fn joined(mux: &mut Mux, client: ClientId, root: &str) {
    let asked = said(mux.joins(client));
    assert_eq!(asked[0].1["method"], "Target.attachToBrowserTarget");
    let id = &asked[0].1["id"];
    let answer = json!({"id": id, "result": {"sessionId": root}}).to_string();
    assert_eq!(said(mux.chrome_says(&answer)), []);
}

#[test]
fn two_clients_never_hear_each_other() {
    let mut mux = Mux::default();
    joined(&mut mux, FUXX, "R1");
    joined(&mut mux, TEST, "R2");

    // Both use number 1, for the browser itself.
    let a = said(mux.client_says(FUXX, r#"{"id":1,"method":"A.a","params":{}}"#));
    let b = said(mux.client_says(TEST, r#"{"id":1,"method":"B.b","params":{}}"#));
    assert_eq!(
        (&a[0].1["sessionId"], &b[0].1["sessionId"]),
        (&json!("R1"), &json!("R2"))
    );
    assert_ne!(a[0].1["id"], b[0].1["id"]);

    // The answers come back the other way round, each under its own number and without the session it never named.
    let answer = json!({"id": b[0].1["id"], "sessionId": "R2", "result": {"for": "test"}});
    assert_eq!(
        said(mux.chrome_says(&answer.to_string())),
        [(Some(TEST), json!({"id": 1, "result": {"for": "test"}}))]
    );
    let answer =
        json!({"id": a[0].1["id"], "sessionId": "R1", "error": {"code": 1, "message": "no"}});
    assert_eq!(
        said(mux.chrome_says(&answer.to_string())),
        [(
            Some(FUXX),
            json!({"id": 1, "error": {"code": 1, "message": "no"}})
        )]
    );

    // An event goes to the client whose session it is on.
    let event = r#"{"method":"Target.targetCreated","params":{"n":1},"sessionId":"R2"}"#;
    assert_eq!(
        said(mux.chrome_says(event)),
        [(
            Some(TEST),
            json!({"method": "Target.targetCreated", "params": {"n": 1}})
        )]
    );
}

#[test]
fn a_page_s_session_belongs_to_who_attached() {
    let mut mux = Mux::default();
    joined(&mut mux, FUXX, "R1");
    joined(&mut mux, TEST, "R2");
    let attached = json!({"method": "Target.attachedToTarget", "sessionId": "R2",
        "params": {"sessionId": "P2", "targetInfo": {}}});
    assert_eq!(
        said(mux.chrome_says(&attached.to_string()))[0].0,
        Some(TEST)
    );

    // A page's own events keep their session: that is how the client tells its pages apart.
    let event = json!({"method": "Page.loadEventFired", "params": {}, "sessionId": "P2"});
    assert_eq!(
        said(mux.chrome_says(&event.to_string())),
        [(Some(TEST), event)]
    );

    // A frame inside that page is attached on the page's session.
    let inner = json!({"method": "Target.attachedToTarget", "sessionId": "P2", "params": {"sessionId": "F2"}});
    mux.chrome_says(&inner.to_string());
    let event = json!({"method": "X.y", "sessionId": "F2"});
    assert_eq!(said(mux.chrome_says(&event.to_string()))[0].0, Some(TEST));

    // Let go of: nobody's any more.
    let gone = json!({"method": "Target.detachedFromTarget", "sessionId": "R2", "params": {"sessionId": "P2"}});
    mux.chrome_says(&gone.to_string());
    let event = json!({"method": "Page.loadEventFired", "sessionId": "P2"});
    assert_eq!(said(mux.chrome_says(&event.to_string())), []);
}

#[test]
fn a_client_can_t_speak_on_another_s_session() {
    let mut mux = Mux::default();
    joined(&mut mux, FUXX, "R1");
    joined(&mut mux, TEST, "R2");
    let call = r#"{"id":5,"method":"Page.navigate","params":{},"sessionId":"R1"}"#;
    assert_eq!(
        said(mux.client_says(TEST, call)),
        [(
            Some(TEST),
            json!({"id": 5, "sessionId": "R1",
            "error": {"code": -32001, "message": "Session with given id not found."}})
        )]
    );
}

#[test]
fn what_is_asked_before_the_session_is_there_waits_for_it() {
    let mut mux = Mux::default();
    let attach = said(mux.joins(TEST));
    assert_eq!(
        said(mux.client_says(TEST, r#"{"id":1,"method":"A.a"}"#)),
        []
    );
    assert_eq!(
        said(mux.client_says(TEST, r#"{"id":2,"method":"B.b"}"#)),
        []
    );
    let answer = json!({"id": attach[0].1["id"], "result": {"sessionId": "R2"}}).to_string();
    let sent = said(mux.chrome_says(&answer));
    let methods: Vec<_> = sent
        .iter()
        .map(|(_, m)| m["method"].as_str().unwrap())
        .collect();
    assert_eq!(methods, ["A.a", "B.b"]);
    assert!(
        sent.iter()
            .all(|(to, m)| to.is_none() && m["sessionId"] == "R2")
    );
}

#[test]
fn a_client_that_leaves_lets_go_and_its_answers_go_nowhere() {
    let mut mux = Mux::default();
    joined(&mut mux, TEST, "R2");
    let call = said(mux.client_says(TEST, r#"{"id":1,"method":"A.a"}"#));
    let bye = said(mux.leaves(TEST));
    assert_eq!(bye[0].1["method"], "Target.detachFromTarget");
    assert_eq!(bye[0].1["params"], json!({"sessionId": "R2"}));
    let late = json!({"id": call[0].1["id"], "sessionId": "R2", "result": {}}).to_string();
    assert_eq!(said(mux.chrome_says(&late)), []);
    let event = r#"{"method":"X.y","sessionId":"R2"}"#;
    assert_eq!(said(mux.chrome_says(event)), []);
}

#[test]
fn nonsense_from_either_side_goes_nowhere() {
    let mut mux = Mux::default();
    joined(&mut mux, TEST, "R2");
    assert_eq!(said(mux.client_says(TEST, "{")), []);
    assert_eq!(said(mux.client_says(TEST, r#"{"method":"no number"}"#)), []);
    assert_eq!(said(mux.chrome_says("nope")), []);
    assert_eq!(said(mux.chrome_says(r#"{"id":99,"result":{}}"#)), []);
}
