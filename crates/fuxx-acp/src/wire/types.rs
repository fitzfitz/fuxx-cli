//! ACP's messages, typed: the answers and updates fuxx reads, and the params fuxx sends. Tolerant on purpose
//! (missing fields default, unknown kinds become `Other`): agents differ and add fields. Owns: the ACP shapes.
//! Must not: decide anything (the session does).

use super::updates::WireToolCall;
use crate::error::AcpError;
use crate::event::{Choice, ConfigOption, ModeInfo, PermKind, PermOption};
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

/// The answer to `session/new` or `session/load` (a load's has no session id), and what the session offers.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct OpenResult {
    pub(crate) session_id: Option<SessionId>,
    pub(crate) modes: Option<Modes>,
    pub(crate) config_options: Option<Vec<WireConfigOption>>,
}

/// The session's modes and the current one.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Modes {
    pub(crate) current_mode_id: Option<String>,
    pub(crate) available_modes: Vec<WireMode>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireMode {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: Option<String>,
}

impl WireMode {
    pub(crate) fn into_mode(self) -> ModeInfo {
        ModeInfo {
            id: self.id,
            name: self.name,
            description: self.description,
        }
    }
}

/// The answer to `session/set_config_option`: every option as it is now.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct ConfigOptionsResult {
    pub(crate) config_options: Vec<WireConfigOption>,
}

/// One config option on the wire.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireConfigOption {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    current_value: Value,
    #[serde(default)]
    options: Vec<WireChoice>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct WireChoice {
    value: Value,
    name: String,
    description: Option<String>,
}

/// A value as text: a string as it is, anything else (a boolean option's) as JSON.
fn as_text(value: Value) -> String {
    match value {
        Value::String(s) => s,
        other => other.to_string(),
    }
}

impl WireConfigOption {
    pub(crate) fn into_option(self) -> ConfigOption {
        ConfigOption {
            id: self.id,
            name: self.name,
            category: self.category,
            current: as_text(self.current_value),
            choices: self
                .options
                .into_iter()
                .map(|c| Choice {
                    value: as_text(c.value),
                    name: c.name,
                    description: c.description,
                })
                .collect(),
        }
    }
}

/// `session/request_permission`'s params: the tool call and the answers offered.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RequestPermission {
    pub(crate) tool_call: WireToolCall,
    #[serde(default)]
    options: Vec<WireOption>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireOption {
    option_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    kind: String,
}

impl RequestPermission {
    pub(crate) fn options(&self) -> Vec<PermOption> {
        self.options
            .iter()
            .map(|o| PermOption {
                id: o.option_id.clone(),
                name: o.name.clone(),
                kind: PermKind::parse(&o.kind),
            })
            .collect()
    }
}

/// The answer to `session/prompt`: how the turn ended.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PromptResult {
    pub(crate) stop_reason: String,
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

/// `session/set_mode`'s params.
pub(crate) fn set_mode(session: &SessionId, mode: &str) -> Value {
    json!({"sessionId": session, "modeId": mode})
}

/// `session/set_config_option`'s params (a select option: `type: "id"`).
pub(crate) fn set_config(session: &SessionId, option: &str, value: &str) -> Value {
    json!({"sessionId": session, "configId": option, "type": "id", "value": value})
}

/// A permission answer: the option picked, or cancelled (`None`).
pub(crate) fn permission_outcome(option: Option<&str>) -> Value {
    match option {
        Some(id) => json!({"outcome": {"outcome": "selected", "optionId": id}}),
        None => json!({"outcome": {"outcome": "cancelled"}}),
    }
}
