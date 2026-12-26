//! Deleting a thread through a one-shot app-server (fuxx's M11az, Codex 0.174.0): `thread/delete` removes the
//! thread's rollout, its own files and its database rows, then answers `{}`.

use serde_json::json;

use crate::one_shot;

/// Codex's words for a thread whose rollout is gone already (deleted outside fuxx): done, not a failure.
const ALREADY_GONE: &str = "no rollout found";

/// The lines that delete thread `id`: `initialize`, `initialized`, then `thread/delete`.
pub fn delete_thread_lines(id: &str, client_version: &str) -> Vec<String> {
    one_shot::lines("thread/delete", json!({"threadId": id}), client_version)
}

/// The answer to `delete_thread_lines`' `thread/delete`, if `line` is it: done, or Codex's words why not.
pub fn delete_thread_reply(line: &str) -> Option<Result<(), String>> {
    Some(match one_shot::reply(line)? {
        Err(said) if said.starts_with(ALREADY_GONE) => Ok(()),
        said => said.map(|_| ()),
    })
}
