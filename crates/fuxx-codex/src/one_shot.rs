//! One request to a short-lived app-server that opens no thread: the lines to write, and the answer read. Used to delete
//! a thread (`delete`) and to list the models (`list_models`).

use serde_json::{Value, json};

use crate::rpc::Outgoing;

/// The request's id: the second one (after `initialize`).
const ID: i64 = 2;

/// `initialize`, `initialized`, then `method` with `params`.
pub(crate) fn lines(method: &str, params: Value, client_version: &str) -> Vec<String> {
    let mut out = Outgoing::default();
    let (_, init) = out.request(
        "initialize",
        json!({
            "clientInfo": {"name": "fuxx", "version": client_version},
            "capabilities": {"experimentalApi": true},
        }),
    );
    let initialized = Outgoing::notification("initialized", json!({}));
    let (_, asked) = out.request(method, params);
    vec![init, initialized, asked]
}

/// The answer to `lines`' request, if `line` is it: its result, or Codex's words why not.
pub(crate) fn reply(line: &str) -> Option<Result<Value, String>> {
    let mut msg: Value = serde_json::from_str(line).ok()?;
    if msg.get("id")?.as_i64()? != ID {
        return None;
    }
    if let Some(error) = msg.get("error") {
        let said = error["message"].as_str().unwrap_or("Codex refused");
        return Some(Err(said.to_string()));
    }
    msg.get_mut("result").map(|r| Ok(r.take()))
}
