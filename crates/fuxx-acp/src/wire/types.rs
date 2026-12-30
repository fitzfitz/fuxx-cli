//! ACP's messages, typed: the answers and updates fuxx reads, and the params fuxx sends. Tolerant on purpose
//! (missing fields default, unknown kinds become `Other`): agents differ and add fields. Owns: the ACP shapes.
//! Must not: decide anything (the session does).

use super::Payload;
use super::updates::WireToolCall;
use crate::event::{Choice, ConfigOption, ModeInfo, PermKind, PermOption};
use crate::ids::SessionId;
use crate::tool_server::ToolServer;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

/// The answer to `initialize`.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct InitializeResult {
    pub(crate) protocol_version: Option<u64>,
    pub(crate) agent_capabilities: AgentCapabilities,
    /// Kept raw: `wire::auth` reads it leniently, so a strange entry never fails `initialize` (M11aw).
    pub(crate) auth_methods: Value,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct AgentCapabilities {
    pub(crate) load_session: bool,
    pub(crate) prompt_capabilities: PromptCapabilities,
    pub(crate) session_capabilities: SessionCapabilities,
}

/// The session requests an agent serves beyond the basic ones: each offered by being there (`"close": {}`).
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct SessionCapabilities {
    pub(crate) close: Option<serde::de::IgnoredAny>,
    pub(crate) fork: Option<serde::de::IgnoredAny>,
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
    /// The unstable model list (Gemini's), read when no config option is about the model (M11ax Task 5).
    pub(crate) models: Option<SessionModels>,
}

/// The id fuxx gives the model option it makes from `models`.
pub(crate) const MODELS_OPTION: &str = "model";

/// The session's models (unstable ACP) and the current one.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct SessionModels {
    current_model_id: Option<String>,
    available_models: Vec<WireModel>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireModel {
    model_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: Option<String>,
}

impl SessionModels {
    /// As a model option, set through `session/set_model`.
    pub(crate) fn into_option(self) -> ConfigOption {
        ConfigOption {
            id: MODELS_OPTION.into(),
            name: "Model".into(),
            category: Some("model".into()),
            current: self.current_model_id.unwrap_or_default(),
            choices: self
                .available_models
                .into_iter()
                .map(|m| Choice {
                    value: m.model_id,
                    name: m.name,
                    description: m.description,
                })
                .collect(),
        }
    }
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

/// `initialize`'s params: what fuxx is and the drafts it takes part in (no `fs`, no `terminal`: note 95), and that it
/// runs an agent's terminal login (M11aw: `auth.terminal`, and the older `_meta["terminal-auth"]`).
pub(crate) fn initialize(client_version: &str, suggestions: bool) -> Payload {
    let mut session = json!({"notices": {}, "compaction": {}, "cursors": {}});
    if suggestions {
        session["promptSuggestions"] = json!({});
    }
    Payload(json!({
        "protocolVersion": 1,
        "clientCapabilities": {
            "plan": {},
            "subagents": {},
            "elicitation": {"form": {}},
            "session": session,
            "auth": {"terminal": true},
            "_meta": {"terminal-auth": true},
        },
        "clientInfo": {"name": "fuxx", "version": client_version},
    }))
}

/// `session/new`'s params, with `meta` as its `_meta` if any.
pub(crate) fn new_session(cwd: &Path, tools: Option<&ToolServer>, meta: Option<Value>) -> Payload {
    with_meta(json!({"cwd": cwd, "mcpServers": tool_servers(tools)}), meta)
}

/// The session's tool servers: fuxx's own, or none (your own are the agent's to know).
fn tool_servers(tools: Option<&ToolServer>) -> Value {
    let entry = |t: &ToolServer| {
        let env: Vec<Value> = t
            .env
            .iter()
            .map(|(name, value)| json!({"name": name, "value": value}))
            .collect();
        json!({"name": t.name, "command": t.command, "args": t.args, "env": env})
    };
    tools.map(entry).into_iter().collect()
}

/// `session/load`'s params, with `meta` as its `_meta` if any.
pub(crate) fn load_session(
    session: &SessionId,
    cwd: &Path,
    tools: Option<&ToolServer>,
    meta: Option<Value>,
) -> Payload {
    with_meta(
        json!({"sessionId": session, "cwd": cwd, "mcpServers": tool_servers(tools)}),
        meta,
    )
}

/// `session/fork`'s params: `session` kept up to `cursor`, opened as a load is.
pub(crate) fn fork_session(
    session: &SessionId,
    cursor: &str,
    cwd: &Path,
    tools: Option<&ToolServer>,
    meta: Option<Value>,
) -> Payload {
    let mut params = load_session(session, cwd, tools, meta);
    params.0["cursorId"] = json!(cursor);
    params
}

fn with_meta(mut params: Value, meta: Option<Value>) -> Payload {
    if let Some(meta) = meta {
        params["_meta"] = meta;
    }
    Payload(params)
}

/// `session/close`'s params.
pub(crate) fn close_session(session: &SessionId) -> Payload {
    Payload(json!({"sessionId": session}))
}

/// `session/prompt`'s params.
pub(crate) fn prompt(
    session: &SessionId,
    text: &str,
    images: &[crate::event::ImageBlock],
    images_ok: bool,
    files: &[std::path::PathBuf],
) -> Payload {
    let mut blocks = prompt_blocks(text, images, images_ok);
    // After the text (M11ay `@` files): `resource_link` is a baseline prompt block.
    blocks.splice(1..1, files.iter().map(|f| resource_link(f)));
    Payload(json!({"sessionId": session, "prompt": blocks}))
}

/// A file reference: its `file://` uri (percent-encoded) and its name.
fn resource_link(path: &Path) -> Value {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    json!({"type": "resource_link", "uri": file_uri(path), "name": name})
}

/// `path` as a `file://` uri: every byte but the unreserved ones and `/` percent-encoded.
fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(b as char)
            }
            _ => uri.push_str(&format!("%{b:02X}")),
        }
    }
    uri
}

fn text_block(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

fn image_block(mime_type: &str, data: &str) -> Value {
    json!({"type": "image", "mimeType": mime_type, "data": data})
}

/// `session/cancel`'s params.
pub(crate) fn cancel(session: &SessionId) -> Payload {
    Payload(json!({"sessionId": session}))
}

/// A message's prompt blocks: its text, then its images as image blocks when the agent takes them (`images_ok`),
/// else each image's path on a line of its own after the text.
fn prompt_blocks(text: &str, images: &[crate::event::ImageBlock], images_ok: bool) -> Vec<Value> {
    if images_ok {
        let mut blocks = vec![text_block(text)];
        blocks.extend(images.iter().map(|i| image_block(&i.mime_type, &i.data)));
        return blocks;
    }
    let mut text = text.to_string();
    for image in images.iter().filter(|i| !i.path.is_empty()) {
        text.push('\n');
        text.push_str(&image.path);
    }
    vec![text_block(&text)]
}

/// `session/set_mode`'s params.
pub(crate) fn set_mode(session: &SessionId, mode: &str) -> Payload {
    Payload(json!({"sessionId": session, "modeId": mode}))
}

/// `session/set_model`'s params (unstable ACP).
pub(crate) fn set_model(session: &SessionId, model: &str) -> Payload {
    Payload(json!({"sessionId": session, "modelId": model}))
}

/// `session/set_config_option`'s params (a select option: `type: "id"`).
pub(crate) fn set_config(session: &SessionId, option: &str, value: &str) -> Payload {
    Payload(json!({"sessionId": session, "configId": option, "type": "id", "value": value}))
}

/// A permission answer: the option picked, or cancelled (`None`).
pub(crate) fn permission_outcome(option: Option<&str>) -> Payload {
    match option {
        Some(id) => Payload(json!({"outcome": {"outcome": "selected", "optionId": id}})),
        None => Payload(json!({"outcome": {"outcome": "cancelled"}})),
    }
}
