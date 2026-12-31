//! Chrome's DevTools protocol as a state machine without IO (Browser 3): calls become lines to send, lines received
//! become answers and events. `page` is what they tell of one page, `input` what a person does to it, `network` what it asked its servers for, `targets` whose each page is. Must not: read or write anything, or know which page or client a session is.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::{Value, json};

pub mod hands;
pub mod input;
pub mod network;
pub mod page;
pub mod targets;

/// A session with one target (a page, a frame in it, or the browser): what a call is for, and an event is from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SessionId(String);

impl SessionId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One call, until it is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CallId(u64);

/// Why a line from Chrome was no use.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CdpError {
    #[error("Chrome said something that isn't a DevTools message")]
    Unreadable,
    #[error("Chrome answered call {0}, which nobody made")]
    Unasked(u64),
}

/// What a line from Chrome is.
#[derive(Clone, Debug, PartialEq)]
pub enum Incoming {
    /// The call's result, or why it failed.
    Answer(CallId, Result<Value, String>),
    Event {
        on: Option<SessionId>,
        method: String,
        params: Value,
    },
}

#[derive(Deserialize)]
struct Line {
    id: Option<u64>,
    method: Option<String>,
    #[serde(default)]
    params: Value,
    #[serde(default)]
    result: Value,
    error: Option<Failure>,
    #[serde(rename = "sessionId")]
    session: Option<String>,
}

#[derive(Deserialize)]
struct Failure {
    message: String,
}

/// A line from Chrome, read: it can be megabytes, so this is for whichever thread has the time.
pub fn read(line: &str) -> Result<Incoming, CdpError> {
    let line: Line = serde_json::from_str(line).map_err(|_| CdpError::Unreadable)?;
    if let Some(id) = line.id {
        let answer = match line.error {
            Some(failure) => Err(failure.message),
            None => Ok(line.result),
        };
        return Ok(Incoming::Answer(CallId(id), answer));
    }
    Ok(Incoming::Event {
        on: line.session.map(SessionId),
        method: line.method.ok_or(CdpError::Unreadable)?,
        params: line.params,
    })
}

/// Ask the helper for the door other clients come in by: a line of its own, beside Chrome's.
pub const DOOR: &str = r#"{"fuxx":"door"}"#;

/// What the helper answers to that: the door's address, or why there is none. None: it is a line of Chrome's.
pub fn door(line: &str) -> Option<Result<String, String>> {
    if !line.starts_with(r#"{"door":"#) {
        return None;
    }
    let mut answer: Value = serde_json::from_str(line).ok()?;
    Some(match answer["door"].take() {
        Value::String(address) => Ok(address),
        _ => Err(answer["error"].as_str().unwrap_or("it didn't open").into()),
    })
}

/// One connection to Chrome: what was asked and isn't answered yet, and what is still to be sent.
#[derive(Debug, Default)]
pub struct Client {
    last: u64,
    waiting: BTreeSet<CallId>,
    lines: Vec<String>,
}

impl Client {
    /// Ask Chrome for `method`, of the target `on` (none: the browser). It goes out with the next `outgoing`.
    pub fn call(&mut self, on: Option<&SessionId>, method: &str, params: Value) -> CallId {
        self.last += 1;
        let mut line = json!({ "id": self.last, "method": method, "params": params });
        if let Some(session) = on {
            line["sessionId"] = session.as_str().into();
        }
        self.lines.push(line.to_string());
        let id = CallId(self.last);
        self.waiting.insert(id);
        id
    }

    /// What is to be sent, in order; each line once.
    pub fn outgoing(&mut self) -> Vec<String> {
        std::mem::take(&mut self.lines)
    }

    /// What Chrome said has arrived (`read`): an answer nobody waits for is an error.
    pub fn takes(&mut self, incoming: &Incoming) -> Result<(), CdpError> {
        match incoming {
            Incoming::Answer(id, _) if !self.waiting.remove(id) => Err(CdpError::Unasked(id.0)),
            _ => Ok(()),
        }
    }

    /// Chrome is gone: every call still waiting, oldest first. Nothing more is sent.
    pub fn closed(&mut self) -> Vec<CallId> {
        self.lines.clear();
        std::mem::take(&mut self.waiting).into_iter().collect()
    }
}

#[cfg(test)]
#[path = "cdp_tests.rs"]
mod tests;
