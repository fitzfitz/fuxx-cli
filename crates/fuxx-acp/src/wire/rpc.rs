//! JSON-RPC 2.0 over newline-delimited JSON: one line in → one `Incoming`; fuxx's requests, notifications and answers
//! → one line each. Owns: framing and fuxx's request ids. Must not: know ACP's methods.

use super::Payload;
use crate::error::AcpError;
use crate::ids::RpcId;
use serde_json::{Value, json};

/// One message from the agent.
#[derive(Debug, PartialEq)]
pub(crate) enum Incoming {
    /// The answer to one of fuxx's requests.
    Response {
        id: RpcId,
        result: Result<Payload, AcpError>,
    },
    /// The agent asks fuxx for something; it waits for an answer.
    Request {
        id: RpcId,
        method: String,
        params: Payload,
    },
    /// The agent tells fuxx something; no answer.
    Notification { method: String, params: Payload },
}

/// The message on `line`; None for anything that isn't a JSON-RPC object.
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
            Some(id) => Incoming::Request {
                id,
                method,
                params: Payload(params),
            },
            None => Incoming::Notification {
                method,
                params: Payload(params),
            },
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
        result: Ok(Payload(result)),
    })
}

/// fuxx's side of the framing: numbers its requests from 1.
#[derive(Debug, Default)]
pub(crate) struct Outgoing {
    last: i64,
}

impl Outgoing {
    /// A request: its id (to match the answer) and its line.
    pub(crate) fn request(&mut self, method: &str, params: Payload) -> (RpcId, String) {
        self.last += 1;
        let id = RpcId::Num(self.last.into());
        let line =
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params.0}).to_string();
        (id, line)
    }

    /// A notification (no id, no answer).
    pub(crate) fn notification(method: &str, params: Payload) -> String {
        json!({"jsonrpc": "2.0", "method": method, "params": params.0}).to_string()
    }

    /// The answer to the agent's request `id`.
    pub(crate) fn respond(id: &RpcId, result: Payload) -> String {
        json!({"jsonrpc": "2.0", "id": id, "result": result.0}).to_string()
    }

    /// An error answer to the agent's request `id`.
    pub(crate) fn error(id: &RpcId, error: &AcpError) -> String {
        json!({"jsonrpc": "2.0", "id": id, "error": {"code": error.code(), "message": error.to_string()}}).to_string()
    }
}

#[cfg(test)]
mod tests;
