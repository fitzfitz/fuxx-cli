//! The scripting protocol without any I/O: request/reply shapes, session targets, key names,
//! and wait conditions. The socket server, CLI and MCP server are built on this.
//!
//! One JSON object per line. Pure and GPUI-free, so every rule is unit-tested.

use serde::{Deserialize, Serialize};

use crate::status::Status;
use std::path::{Path, PathBuf};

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
    "browser.hover",
    "browser.scroll",
    "browser.select",
    "browser.check",
    "browser.uncheck",
    "browser.upload",
    "browser.drag",
    "browser.dialog",
    "browser.find",
    "browser.highlight",
    "browser.console",
    "browser.network",
    "browser.device",
    "browser.cdp",
    "browser.read",
    "browser.eval",
    "browser.wait",
    "browser.screenshot",
    "browser.url",
    "browser.back",
    "browser.reload",
    "browser.close",
    "browser.tabs",
    "browser.tab",
    "browser.new_tab",
    "browser.comments",
];

/// An agent tab's own tools (M11bf): each request carries the tab's secret, and they are answered with scripting off too.
/// Not for scripts, so `system.version` doesn't list them.
pub const TAB_METHODS: &[&str] = &["tab.list", "tab.ask", "tab.read"];

/// Whether `request` says it is an agent tab's own tool's, by the tab's secret: a `browser.*` one is then for that tab's
/// browser, not a terminal's.
pub fn of_a_tab(request: &Request) -> bool {
    !request.params["secret"].is_null()
}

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
    if let Some(rest) = s.strip_prefix('s')
        && digits(rest)
        && let Ok(id) = rest.parse()
    {
        return Target::Id(id);
    }
    if let Some(rest) = s.strip_prefix('a')
        && digits(rest)
        && let Ok(id) = rest.parse()
    {
        return Target::Agent(id);
    }
    if let Some(rest) = s.strip_prefix('#')
        && digits(rest)
        && let Ok(n) = rest.parse()
    {
        return Target::Number(n);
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

/// `~/Library/Application Support/fuxx/fuxx.sock`.
pub fn socket_path(home: &Path) -> PathBuf {
    home.join("Library/Application Support/fuxx/fuxx.sock")
}

#[cfg(test)]
#[path = "scripting_tests.rs"]
mod tests;
