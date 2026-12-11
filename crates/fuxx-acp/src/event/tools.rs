//! Tool calls and the plan, as fuxx sees them. Owns: `ToolCall` and its parts, `PlanEntry`. Must not: parse JSON.

use crate::ids::{SessionId, ToolCallId};
use std::path::PathBuf;

/// One tool call, as far as the agent has said: it fills in over the call's updates.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: ToolCallId,
    /// The agent's own words for it ("ls", "Write notes.txt").
    pub title: String,
    pub kind: ToolKind,
    pub content: Vec<ToolContent>,
    /// The files it touches.
    pub locations: Vec<PathBuf>,
    /// Its input, pretty-printed JSON; None when the agent gave none.
    pub raw_input: Option<String>,
    /// The agent announced it before its input (an empty `rawInput`: Claude's, while the model still writes the
    /// command) and the input hasn't come yet: its title is a placeholder ("Terminal"), not its words.
    pub input_pending: bool,
    /// The subagent lane it runs in (its child session); None: the main agent's.
    pub parent: Option<SessionId>,
}

impl ToolCall {
    /// A call known only by its id.
    pub(crate) fn empty(id: ToolCallId) -> Self {
        ToolCall {
            id,
            title: String::new(),
            kind: ToolKind::Other(String::new()),
            content: Vec::new(),
            locations: Vec::new(),
            raw_input: None,
            input_pending: false,
            parent: None,
        }
    }

    /// Its text content, one block per line; None when it has none.
    pub(crate) fn text(&self) -> Option<String> {
        let texts: Vec<&str> = self
            .content
            .iter()
            .filter_map(|c| match c {
                ToolContent::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect();
        (!texts.is_empty()).then(|| texts.join("\n"))
    }
}

/// What kind of tool it is, as ACP names kinds.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Execute,
    Think,
    Fetch,
    SwitchMode,
    Other(String),
}

impl ToolKind {
    pub(crate) fn parse(kind: &str) -> Self {
        match kind {
            "read" => ToolKind::Read,
            "edit" => ToolKind::Edit,
            "delete" => ToolKind::Delete,
            "move" => ToolKind::Move,
            "search" => ToolKind::Search,
            "execute" => ToolKind::Execute,
            "think" => ToolKind::Think,
            "fetch" => ToolKind::Fetch,
            "switch_mode" => ToolKind::SwitchMode,
            other => ToolKind::Other(other.to_string()),
        }
    }
}

/// One piece of a tool call's content.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolContent {
    Text(String),
    /// A file change: the whole old text (None: a new file) and the whole new text.
    Diff {
        path: PathBuf,
        old: Option<String>,
        new: String,
    },
    /// Content fuxx doesn't show (images, terminals, …).
    Other,
}

/// One step of the agent's plan.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanEntry {
    pub text: String,
    pub state: PlanState,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlanState {
    Pending,
    Active,
    Done,
}

impl PlanState {
    pub(crate) fn parse(status: &str) -> Self {
        match status {
            "in_progress" => PlanState::Active,
            "completed" => PlanState::Done,
            _ => PlanState::Pending,
        }
    }
}
