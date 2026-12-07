//! Deleting a thread through a one-shot app-server (fuxx's M11az): the lines written, and the answer read.

use serde_json::Value;

#[test]
fn delete_thread_round_trips() {
    let id = "01a23f6c-1684-7841-9f20-548fb471a273";
    let lines = fuxx_codex::delete_thread_lines(id, "1.0");
    let parsed: Vec<Value> = lines
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let methods: Vec<&str> = parsed
        .iter()
        .map(|m| m["method"].as_str().unwrap())
        .collect();
    assert_eq!(methods, ["initialize", "initialized", "thread/delete"]);
    assert_eq!(parsed[2]["params"], serde_json::json!({"threadId": id}));
    let delete_id = parsed[2]["id"].clone();

    let ok = format!(r#"{{"id":{delete_id},"result":{{}}}}"#);
    assert_eq!(fuxx_codex::delete_thread_reply(&ok), Some(Ok(())));
    // Gone already (deleted outside fuxx): done.
    let gone = format!(
        r#"{{"error":{{"code":-32600,"message":"no rollout found for thread id {id}"}},"id":{delete_id}}}"#
    );
    assert_eq!(fuxx_codex::delete_thread_reply(&gone), Some(Ok(())));
    let refused =
        format!(r#"{{"error":{{"code":-32603,"message":"database is locked"}},"id":{delete_id}}}"#);
    assert_eq!(
        fuxx_codex::delete_thread_reply(&refused),
        Some(Err("database is locked".to_string()))
    );
    // The initialize answer and notifications aren't it.
    assert_eq!(
        fuxx_codex::delete_thread_reply(r#"{"id":1,"result":{"userAgent":"x"}}"#),
        None
    );
    assert_eq!(
        fuxx_codex::delete_thread_reply(r#"{"method":"thread/deleted","params":{}}"#),
        None
    );
    assert_eq!(fuxx_codex::delete_thread_reply("not json"), None);
}
