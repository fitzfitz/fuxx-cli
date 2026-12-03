//! ACP's messages, typed: the answers and updates fuxx reads, and the params fuxx sends. Tolerant on purpose
//! (missing fields default, unknown kinds become `Other`): agents differ and add fields. Owns: the ACP shapes.
//! Must not: decide anything (the session does).

use crate::error::AcpError;
use crate::ids::SessionId;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::Path;

/// `value` as a `T`; a shape it can't take is `InvalidParams`.
pub(crate) fn read<T: DeserializeOwned>(value: Value) -> Result<T, AcpError> {
    serde_json::from_value(value).map_err(|e| AcpError::InvalidParams(e.to_string()))
}

/// The answer to `initialize`.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct InitializeResult {
    pub(crate) agent_capabilities: AgentCapabilities,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct AgentCapabilities {
    pub(crate) load_session: bool,
    pub(crate) prompt_capabilities: PromptCapabilities,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct PromptCapabilities {
    pub(crate) image: bool,
}

/// The answer to `session/new`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NewSessionResult {
    pub(crate) session_id: SessionId,
}

/// The answer to `session/prompt`: how the turn ended.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PromptResult {
    pub(crate) stop_reason: String,
}

/// A `session/update` notification.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SessionNotification {
    pub(crate) update: SessionUpdate,
}

/// One update, by its `sessionUpdate` kind.
#[derive(Debug, Deserialize)]
#[serde(tag = "sessionUpdate", rename_all = "snake_case")]
pub(crate) enum SessionUpdate {
    AgentMessageChunk(Chunk),
    AgentThoughtChunk(Chunk),
    /// A message of yours, replayed by `session/load` (its content is read from Task 2 on).
    UserMessageChunk {},
    #[serde(other)]
    Other,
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

/// `initialize`'s params: what fuxx is and the drafts it takes part in (no `fs`, no `terminal`: note 95).
pub(crate) fn initialize(client_version: &str) -> Value {
    json!({
        "protocolVersion": 1,
        "clientCapabilities": {
            "plan": {},
            "subagents": {},
            "elicitation": {"form": {}},
            "session": {"promptSuggestions": {}, "notices": {}, "compaction": {}},
        },
        "clientInfo": {"name": "fuxx", "version": client_version},
    })
}

/// `session/new`'s params.
pub(crate) fn new_session(cwd: &Path) -> Value {
    json!({"cwd": cwd, "mcpServers": []})
}

/// `session/load`'s params.
pub(crate) fn load_session(session: &SessionId, cwd: &Path) -> Value {
    json!({"sessionId": session, "cwd": cwd, "mcpServers": []})
}

/// `session/prompt`'s params.
pub(crate) fn prompt(session: &SessionId, blocks: Vec<Value>) -> Value {
    json!({"sessionId": session, "prompt": blocks})
}

pub(crate) fn text_block(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

pub(crate) fn image_block(mime_type: &str, data: &str) -> Value {
    json!({"type": "image", "mimeType": mime_type, "data": data})
}

/// `session/cancel`'s params.
pub(crate) fn cancel(session: &SessionId) -> Value {
    json!({"sessionId": session})
}

/// A message's prompt blocks: its text, then its images as image blocks when the agent takes them (`images_ok`),
/// else each image's path on a line of its own after the text.
pub(crate) fn prompt_blocks(
    text: &str,
    images: &[crate::event::ImageBlock],
    images_ok: bool,
) -> Vec<Value> {
    if images_ok {
        let mut blocks = vec![text_block(text)];
        blocks.extend(images.iter().map(|i| image_block(&i.mime_type, &i.data)));
        return blocks;
    }
    let mut text = text.to_string();
    for image in images {
        text.push('\n');
        text.push_str(&image.path);
    }
    vec![text_block(&text)]
}
