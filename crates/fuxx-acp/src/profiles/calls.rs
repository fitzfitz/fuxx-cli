//! What an agent's tool call also says, as its profile reads it (M11bj): a subagent it starts as a call of its own,
//! a background shell its result names, and the call's input as JSON for reading either. Owns: those shapes.

use crate::event::ToolCall;
use serde_json::Value;

/// A subagent an agent starts as one tool call of its own (M11bj: opencode's `task`, Gemini's delegations): the
/// lane's title, and the task it was given when the call says.
#[derive(Clone, Debug, PartialEq)]
pub struct SubagentCall {
    pub title: String,
    pub task: Option<String>,
}

/// A background shell an agent names only in a call's result (M11bj: Gemini's "moved to background (PID: N)"): its
/// process, and its log under the agent's own folder (`session_home`), when known.
#[derive(Clone, Debug, PartialEq)]
pub struct BackgroundShell {
    pub pid: u32,
    pub log: Option<std::path::PathBuf>,
}

/// A tool call's input as JSON (it arrives as text).
pub(crate) fn input_of(call: &ToolCall) -> Option<Value> {
    serde_json::from_str(call.raw_input.as_deref()?).ok()
}
