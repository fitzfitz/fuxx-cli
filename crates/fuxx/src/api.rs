//! The scripting protocol without any I/O: request/reply shapes, session targets, key names,
//! and wait conditions. The socket server, CLI and MCP server are built on this.
//!
//! One JSON object per line. Pure and GPUI-free, so every rule is unit-tested.

use serde::{Deserialize, Serialize};

use crate::agent_conversation::Answer;
use crate::keys::key_to_bytes;
use crate::status::Status;

/// Every method name the protocol accepts.
pub const METHODS: &[&str] = &[
    "system.ping",
    "system.version",
    "session.list",
    "session.new",
    "session.close",
    "session.focus",
    "session.rename",
    "session.send",
    "session.key",
    "session.paste",
    "session.read",
    "session.status",
    "session.question",
    "session.answer",
    "session.wait",
    "session.note",
    "session.progress",
    "pane.equalize",
    "preset.list",
    "notify",
    "link.open",
    "events.subscribe",
];

/// The agent browser's methods (M10c), answered by the window (`system.version` lists both).
pub const BROWSER_METHODS: &[&str] = &[
    "browser.open",
    "browser.snapshot",
    "browser.click",
    "browser.fill",
    "browser.press",
    "browser.read",
    "browser.eval",
    "browser.wait",
    "browser.screenshot",
    "browser.url",
    "browser.back",
    "browser.reload",
    "browser.close",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    pub method: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ApiError {
    pub code: &'static str,
    pub message: String,
}

impl ApiError {
    fn new(code: &'static str, msg: impl Into<String>) -> Self {
        Self {
            code,
            message: msg.into(),
        }
    }
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::new("bad_request", msg)
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new("not_found", msg)
    }
    pub fn ambiguous(msg: impl Into<String>) -> Self {
        Self::new("ambiguous", msg)
    }
    pub fn refused(msg: impl Into<String>) -> Self {
        Self::new("refused", msg)
    }
    pub fn unknown_method(msg: impl Into<String>) -> Self {
        Self::new("unknown_method", msg)
    }
    pub fn timeout(msg: impl Into<String>) -> Self {
        Self::new("timeout", msg)
    }
    pub fn unavailable(msg: impl Into<String>) -> Self {
        Self::new("unavailable", msg)
    }
}

/// One reply line (no trailing newline). `id` is `null` when the request had none.
pub fn reply(id: Option<u64>, result: Result<serde_json::Value, ApiError>) -> String {
    let id = serde_json::json!(id);
    let value = match result {
        Ok(result) => serde_json::json!({ "id": id, "result": result }),
        Err(error) => serde_json::json!({ "id": id, "error": error }),
    };
    value.to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// `s<digits>`: the session's stable id.
    Id(u64),
    /// `a<digits>`: an agent tab's id (M11aa), from a per-run counter starting at 1.
    Agent(u64),
    /// `#<digits>`: its 1-based place in the sidebar.
    Number(usize),
    /// Anything else: its label, case-insensitively.
    Name(String),
}

pub fn parse_target(s: &str) -> Target {
    let digits = |rest: &str| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit());
    if let Some(rest) = s.strip_prefix('s') {
        if digits(rest) {
            if let Ok(id) = rest.parse() {
                return Target::Id(id);
            }
        }
    }
    if let Some(rest) = s.strip_prefix('a')
        && digits(rest)
        && let Ok(id) = rest.parse()
    {
        return Target::Agent(id);
    }
    if let Some(rest) = s.strip_prefix('#') {
        if digits(rest) {
            if let Ok(n) = rest.parse() {
                return Target::Number(n);
            }
        }
    }
    Target::Name(s.to_string())
}

/// A session as the resolver sees it, in sidebar order.
#[derive(Debug, Clone)]
pub struct SessionRef {
    pub id: u64,
    pub label: String,
}

/// Pick the session a command is about. No target means the calling session, or the focused
/// one when there's no caller (outside fuxx). A caller that's gone is an error: acting on
/// whatever is focused instead could type into the wrong agent.
pub fn resolve(
    target: Option<&Target>,
    sessions: &[SessionRef],
    caller: Option<u64>,
    focused: Option<u64>,
) -> Result<u64, ApiError> {
    let exists = |id: u64| sessions.iter().any(|s| s.id == id);
    match target {
        None => match caller {
            Some(id) if exists(id) => Ok(id),
            Some(id) => Err(ApiError::not_found(format!("your session s{id} is gone"))),
            None => focused
                .filter(|&id| exists(id))
                .ok_or_else(|| ApiError::not_found("no session to act on")),
        },
        Some(Target::Id(id)) => {
            if exists(*id) {
                Ok(*id)
            } else {
                Err(ApiError::not_found(format!("no session s{id}")))
            }
        }
        // Only status, question, answer and wait take an agent tab (`Workspace::agent_target`);
        // everything that resolves here acts on a terminal.
        Some(Target::Agent(n)) => Err(not_a_terminal(*n)),
        Some(Target::Number(n)) => n
            .checked_sub(1)
            .and_then(|i| sessions.get(i))
            .map(|s| s.id)
            .ok_or_else(|| ApiError::not_found(format!("no session #{n}"))),
        Some(Target::Name(name)) => {
            let want = name.to_lowercase();
            let hits: Vec<u64> = sessions
                .iter()
                .filter(|s| s.label.to_lowercase() == want)
                .map(|s| s.id)
                .collect();
            match hits.as_slice() {
                [] => Err(ApiError::not_found(format!("no session named \"{name}\""))),
                [id] => Ok(*id),
                many => {
                    let ids: Vec<String> = many.iter().map(|id| format!("s{id}")).collect();
                    Err(ApiError::ambiguous(format!(
                        "\"{name}\" matches {}",
                        ids.join(", ")
                    )))
                }
            }
        }
    }
}

/// What a terminal-only request on agent tab `a<n>` says.
pub fn not_a_terminal(n: u64) -> ApiError {
    ApiError::bad_request(format!("a{n} is an agent tab, not a terminal"))
}

/// `session.answer`'s text for an agent tab's permission: `y`, `yes` or `allow` (any case,
/// trimmed) allow it, `always` allows it from now on, and anything else denies it with the text
/// as the reason (none when blank).
pub fn answer_action(text: &str) -> Answer {
    let text = text.trim();
    match text.to_lowercase().as_str() {
        "y" | "yes" | "allow" => Answer::Allowed,
        "always" => Answer::AlwaysAllowed,
        "" => Answer::Denied(None),
        _ => Answer::Denied(Some(text.to_string())),
    }
}

/// Bytes for a key name like `enter`, `ctrl-c`, `alt-left`, `shift-tab`, `f5`.
pub fn key_bytes(name: &str, app_cursor: bool) -> Option<Vec<u8>> {
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    let mut rest = name;
    loop {
        if let Some(r) = rest.strip_prefix("ctrl-") {
            ctrl = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("alt-") {
            alt = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("shift-") {
            shift = true;
            rest = r;
        } else {
            break;
        }
    }
    let mut chars = rest.chars();
    let (key, key_char) = match (chars.next(), chars.next()) {
        (Some(c), None) => {
            let shown = if shift {
                c.to_uppercase().to_string()
            } else {
                c.to_string()
            };
            (c.to_lowercase().to_string(), Some(shown))
        }
        _ => {
            let lower = rest.to_lowercase();
            let key = if lower == "esc" {
                "escape".to_string()
            } else {
                lower
            };
            let key_char = (key == "space").then(|| " ".to_string());
            (key, key_char)
        }
    };
    key_to_bytes(&key, key_char.as_deref(), ctrl, alt, shift, app_cursor)
}

#[derive(Debug, Clone, PartialEq)]
pub enum WaitFor {
    Status(Status),
    Change,
    Exit,
    Text(String),
}

/// A non-empty `text` wins (empty counts as absent); otherwise `for_` (default `waiting`): `change`, `exit`, or a status name.
pub fn parse_wait(for_: Option<&str>, text: Option<&str>) -> Result<WaitFor, ApiError> {
    if let Some(t) = text.filter(|t| !t.is_empty()) {
        return Ok(WaitFor::Text(t.to_string()));
    }
    match for_.unwrap_or("waiting") {
        "change" => Ok(WaitFor::Change),
        "exit" => Ok(WaitFor::Exit),
        other => Status::parse(other).map(WaitFor::Status).ok_or_else(|| {
            ApiError::bad_request(format!(
                "unknown wait condition \"{other}\" (idle, working, waiting, done, change, exit)"
            ))
        }),
    }
}

pub fn wait_met(cond: &WaitFor, start: Status, now: Status, screen: &str, exited: bool) -> bool {
    match cond {
        WaitFor::Exit => exited,
        WaitFor::Change => exited || now != start,
        WaitFor::Status(s) => now == *s,
        WaitFor::Text(t) => screen.contains(t.as_str()),
    }
}

#[cfg(test)]
#[path = "api_tests.rs"]
mod tests;
