//! Codex's framing: JSON-RPC over newline-delimited JSON, its messages without the `"jsonrpc"` field (fuxx's carry
//! it; Codex takes both). One line in → one `Incoming`; fuxx's requests, notifications and answers → one line each.
//! Owns: framing and fuxx's request ids. Must not: know Codex's methods. (A twin of `fuxx_acp`'s private framing,
//! kept apart because that crate keeps its payloads opaque and Codex's dialect differs.)

use fuxx_acp::{AcpError, RpcId};
use serde_json::{Value, json};

/// One message from Codex.
#[derive(Debug, PartialEq)]
pub(crate) enum Incoming {
    /// The answer to one of fuxx's requests.
    Response {
        id: RpcId,
        result: Result<Value, AcpError>,
    },
    /// Codex asks fuxx for something (an approval, a question); it waits for an answer.
    Request {
        id: RpcId,
        method: String,
        params: Value,
    },
    /// Codex tells fuxx something; no answer.
    Notification { method: String, params: Value },
}

/// The message on `line`; None for anything that isn't a JSON object.
pub(crate) fn parse(line: &str) -> Option<Incoming> {
    let Value::Object(mut msg) = serde_json::from_str::<Value>(line).ok()? else {
        return None;
    };
    let id = msg
        .remove("id")
        .and_then(|v| serde_json::from_value::<RpcId>(v).ok());
    let params = msg.remove("params").unwrap_or(Value::Null);
    if let Some(Value::String(method)) = msg.remove("method") {
        return Some(match id {
            Some(id) => Incoming::Request { id, method, params },
            None => Incoming::Notification { method, params },
        });
    }
    let id = id?;
    if let Some(error) = msg.remove("error") {
        let code = error.get("code").and_then(Value::as_i64).unwrap_or(-32603);
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("error")
            .to_string();
        return Some(Incoming::Response {
            id,
            result: Err(AcpError::Rpc { code, message }),
        });
    }
    let result = msg.remove("result").unwrap_or(Value::Null);
    Some(Incoming::Response {
        id,
        result: Ok(result),
    })
}

/// fuxx's side of the framing: numbers its requests from 1.
#[derive(Debug, Default)]
pub(crate) struct Outgoing {
    last: i64,
}

impl Outgoing {
    /// A request: its id (to match the answer) and its line.
    pub(crate) fn request(&mut self, method: &str, params: Value) -> (RpcId, String) {
        self.last += 1;
        let id = RpcId::Num(self.last.into());
        let line =
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
        (id, line)
    }

    /// A notification (no id, no answer).
    pub(crate) fn notification(method: &str, params: Value) -> String {
        json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string()
    }

    /// The answer to Codex's request `id`.
    pub(crate) fn respond(id: &RpcId, result: Value) -> String {
        json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
    }

    /// An error answer to Codex's request `id`.
    pub(crate) fn error(id: &RpcId, error: &AcpError) -> String {
        json!({"jsonrpc": "2.0", "id": id, "error": {"code": error.code(), "message": error.to_string()}})
            .to_string()
    }
}
