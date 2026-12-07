//! Deleting a thread through a one-shot app-server (fuxx's M11az, Codex 0.174.0): `thread/delete` removes the
//! thread's rollout, its own files and its database rows, then answers `{}`.

use serde_json::{Value, json};

use crate::rpc::Outgoing;

/// The `thread/delete` request's id: the second request (after `initialize`).
const DELETE_ID: i64 = 2;

/// Codex's words for a thread whose rollout is gone already (deleted outside fuxx): done, not a failure.
const ALREADY_GONE: &str = "no rollout found";

/// The lines that delete thread `id`: `initialize`, `initialized`, then `thread/delete`.
pub fn delete_thread_lines(id: &str, client_version: &str) -> Vec<String> {
    let mut out = Outgoing::default();
    let (_, init) = out.request(
        "initialize",
        json!({
            "clientInfo": {"name": "fuxx", "version": client_version},
            "capabilities": {"experimentalApi": true},
        }),
    );
    let initialized = Outgoing::notification("initialized", json!({}));
    let (_, delete) = out.request("thread/delete", json!({"threadId": id}));
    vec![init, initialized, delete]
}

/// The answer to `delete_thread_lines`' `thread/delete`, if `line` is it: done, or Codex's words why not.
pub fn delete_thread_reply(line: &str) -> Option<Result<(), String>> {
    let msg: Value = serde_json::from_str(line).ok()?;
    if msg.get("id")?.as_i64()? != DELETE_ID {
        return None;
    }
    match msg.get("error") {
        Some(error) => {
            let said = error["message"].as_str().unwrap_or("Codex refused");
            Some(if said.starts_with(ALREADY_GONE) {
                Ok(())
            } else {
                Err(said.to_string())
            })
        }
        None => msg.get("result").map(|_| Ok(())),
    }
}
