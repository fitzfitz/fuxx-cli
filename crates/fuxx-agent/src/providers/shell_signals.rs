//! An agent's own word on its background shells, read on a path other than its own stream (M11bj: Claude's raw
//! messages, which its ACP adapter forwards as they are). The provider whose agent sends them gives the reader
//! (`Provider::shell_signals`); the native path feeds it the calls, the messages and the results.

use serde_json::Value;

use crate::providers::Event;

/// A reader of an agent's own background-shell messages.
pub trait ShellSignals: Send {
    /// Tool call `id` started (or filled in) with `input`.
    fn call(&mut self, id: &str, input: &Value);
    /// One of the agent's own messages.
    fn signal(&mut self, message: &Value) -> Vec<Event>;
    /// Call `call`'s result text.
    fn result(&mut self, call: &str, text: &str) -> Option<Event>;
}
