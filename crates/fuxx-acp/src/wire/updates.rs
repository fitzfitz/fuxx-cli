//! `session/update` notifications, typed: one enum by the `sessionUpdate` kind, tolerant (unknown kinds and content
//! become `Other`). Each wire shape turns itself into fuxx's event types here, so JSON never leaves `wire/`.
//! Owns: the update shapes. Must not: keep state across updates (the session does).

use crate::event::{
    AcpEvent, CompactionState, Cost, PlanEntry, PlanState, ToolCall, ToolContent, ToolKind,
};
use crate::ids::SessionId;
use crate::wire::drafts::{WireSessionMessage, WireSubagent};
use crate::wire::types::WireConfigOption;
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;

/// A `session/update` notification, and the session it is of (a subagent's own updates name its session).
#[derive(Debug, Deserialize)]
pub(crate) struct SessionNotification {
    #[serde(rename = "sessionId", default)]
    pub(crate) session_id: Option<SessionId>,
    pub(crate) update: SessionUpdate,
}

/// One update, by its `sessionUpdate` kind.
#[derive(Debug, Deserialize)]
#[serde(tag = "sessionUpdate", rename_all = "snake_case")]
pub(crate) enum SessionUpdate {
    AgentMessageChunk(Chunk),
    AgentThoughtChunk(Chunk),
    /// A message of yours, replayed by `session/load`.
    UserMessageChunk(Chunk),
    ToolCall(WireToolCall),
    ToolCallUpdate(WireToolCall),
    Plan {
        #[serde(default)]
        entries: Vec<WirePlanEntry>,
    },
    /// One of the agent's plans, whole (ACP's plan operations: sent to a client that declares `plan`).
    PlanUpdate {
        plan: WirePlan,
    },
    /// The agent's plan `plan_id` is gone.
    PlanRemoved {
        #[serde(rename = "planId")]
        plan_id: String,
    },
    CurrentModeUpdate {
        #[serde(rename = "currentModeId")]
        current_mode_id: String,
    },
    AvailableCommandsUpdate {
        #[serde(rename = "availableCommands", default)]
        available_commands: Vec<WireCommand>,
    },
    ConfigOptionUpdate {
        #[serde(rename = "configOptions", default)]
        config_options: Vec<WireConfigOption>,
    },
    UsageUpdate {
        used: u64,
        size: u64,
        #[serde(default)]
        cost: Option<WireCost>,
        #[serde(rename = "_meta", default)]
        meta: Option<Value>,
    },
    PromptSuggestionsUpdate {
        #[serde(default)]
        suggestions: Vec<WireSuggestion>,
    },
    /// A subagent's state (draft).
    SubagentUpdate(WireSubagent),
    /// A message between sessions: main ↔ subagent (draft).
    SessionMessage(WireSessionMessage),
    /// A compaction began or ended (draft; its summary's chunks are `Other`).
    CompactionUpdate(WireCompaction),
    /// A place in the conversation a fork can end at (draft; sent to a client that declares `session.cursors`).
    CursorUpdate(WireCursor),
    #[serde(other)]
    Other,
}

/// A `cursor_update`: the cursor, what it can be used for, and beside what it is.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireCursor {
    pub(crate) cursor_id: String,
    #[serde(default)]
    capabilities: CursorUses,
    #[serde(default)]
    anchor: Option<WireAnchor>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct CursorUses {
    fork: Option<serde::de::IgnoredAny>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireAnchor {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    message_id: Option<String>,
    #[serde(default)]
    position: String,
}

impl WireCursor {
    /// A fork can end here.
    pub(crate) fn forks(&self) -> bool {
        self.capabilities.fork.is_some()
    }

    /// The message of yours it is right before, when it says so.
    pub(crate) fn before_message(&self) -> Option<&str> {
        self.anchor
            .as_ref()
            .filter(|a| a.kind == "user_message" && a.position == "before")?
            .message_id
            .as_deref()
    }
}

/// A `compaction_update`: which compaction, its status, and why it failed.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireCompaction {
    compaction_id: String,
    status: String,
    #[serde(default)]
    error: Option<String>,
}

impl WireCompaction {
    /// fuxx's event; none for a status fuxx doesn't know.
    pub(crate) fn into_event(self) -> Option<AcpEvent> {
        let state = match self.status.as_str() {
            "in_progress" => CompactionState::Running,
            "completed" => CompactionState::Done,
            "failed" => CompactionState::Failed(self.error.unwrap_or_default()),
            "cancelled" => CompactionState::Stopped,
            _ => return None,
        };
        Some(AcpEvent::Compaction {
            id: self.compaction_id,
            state,
        })
    }
}

/// A piece of a message: its content and, when the agent names messages, the message's id.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Chunk {
    pub(crate) content: ContentBlock,
    #[serde(default)]
    pub(crate) message_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ContentBlock {
    Text {
        text: String,
    },
    #[serde(other)]
    Other,
}

impl ContentBlock {
    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            ContentBlock::Text { text } => Some(text),
            ContentBlock::Other => None,
        }
    }
}

/// A tool call or an update to one: every field but the id may be missing (an update says only what changed).
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct WireToolCall {
    pub(crate) tool_call_id: String,
    title: Option<String>,
    kind: Option<String>,
    status: Option<String>,
    content: Option<Vec<WireContent>>,
    locations: Option<Vec<WireLocation>>,
    raw_input: Option<Value>,
    /// What the call gave back, in the agent's own shape (M11bj: agy's `exit_code`).
    raw_output: Option<Value>,
    #[serde(rename = "_meta")]
    meta: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WireContent {
    Content {
        content: ContentBlock,
    },
    Diff {
        path: PathBuf,
        #[serde(rename = "oldText", default)]
        old_text: Option<String>,
        #[serde(rename = "newText")]
        new_text: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
struct WireLocation {
    path: PathBuf,
}

/// How a tool call stands after an update.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ToolStatus {
    Running,
    Completed,
    Failed,
}

impl WireToolCall {
    /// Its `_meta` (an agent's extras), for the profile.
    pub(crate) fn raw_output(&self) -> Option<&Value> {
        self.raw_output.as_ref()
    }

    pub(crate) fn meta(&self) -> Option<&Value> {
        self.meta.as_ref()
    }

    /// Puts what this message says into `call` (content and files replace, as ACP says); the call's status now.
    pub(crate) fn merge_into(self, call: &mut ToolCall) -> ToolStatus {
        if let Some(title) = self.title {
            call.title = title;
        }
        if let Some(kind) = self.kind {
            call.kind = ToolKind::parse(&kind);
        }
        if let Some(content) = self.content {
            call.content = content.into_iter().map(WireContent::into_content).collect();
        }
        if let Some(locations) = self.locations {
            call.locations = locations.into_iter().map(|l| l.path).collect();
        }
        match self.raw_input.filter(|v| !v.is_null()) {
            // Announced before its input: until the input comes, the title is a placeholder.
            Some(input) if input.as_object().is_some_and(|o| o.is_empty()) => {
                call.input_pending = call.raw_input.is_none();
            }
            Some(input) => {
                call.raw_input = serde_json::to_string_pretty(&input).ok();
                call.input_pending = false;
            }
            None => {}
        }
        match self.status.as_deref() {
            Some("completed") => ToolStatus::Completed,
            Some("failed") => ToolStatus::Failed,
            _ => ToolStatus::Running,
        }
    }
}

impl WireContent {
    fn into_content(self) -> ToolContent {
        match self {
            WireContent::Content {
                content: ContentBlock::Text { text },
            } => ToolContent::Text(text),
            WireContent::Diff {
                path,
                old_text,
                new_text,
            } => ToolContent::Diff {
                path,
                old: old_text,
                new: new_text,
            },
            WireContent::Content { .. } | WireContent::Other => ToolContent::Other,
        }
    }
}

/// A `plan_update`'s plan: its id, and its entries when it is a list (`type: "items"`; a markdown plan has none).
#[derive(Debug, Deserialize)]
pub(crate) struct WirePlan {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(rename = "planId", default)]
    pub(crate) plan_id: String,
    #[serde(default)]
    entries: Vec<WirePlanEntry>,
}

impl WirePlan {
    /// Its entries, when it is a list.
    pub(crate) fn into_entries(self) -> Option<Vec<PlanEntry>> {
        (self.kind == "items").then(|| {
            self.entries
                .into_iter()
                .map(WirePlanEntry::into_entry)
                .collect()
        })
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct WirePlanEntry {
    content: String,
    #[serde(default)]
    status: String,
}

impl WirePlanEntry {
    pub(crate) fn into_entry(self) -> PlanEntry {
        PlanEntry {
            text: self.content,
            state: PlanState::parse(&self.status),
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireCommand {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) description: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireCost {
    amount: f64,
    currency: String,
}

impl WireCost {
    pub(crate) fn into_cost(self) -> Cost {
        Cost {
            amount: self.amount,
            currency: self.currency,
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireSuggestion {
    #[serde(default)]
    prompt: Vec<ContentBlock>,
}

impl WireSuggestion {
    /// Its text blocks, joined.
    pub(crate) fn text(&self) -> String {
        self.prompt.iter().filter_map(ContentBlock::text).collect()
    }
}
