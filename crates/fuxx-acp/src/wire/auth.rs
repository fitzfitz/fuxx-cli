//! ACP's terminal auth (M11aw): the logins an agent offers at `initialize` that run in a terminal. Two forms are read:
//! `type: "terminal"` with `args` that follow the agent's own command, and the older `_meta["terminal-auth"]` with a
//! whole command (opencode offers only that one; Claude's adapter both). Entries in neither form, or that don't read,
//! are skipped: a login method never stops a session. Must not: run anything.

use crate::event::LoginMethod;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Method {
    id: String,
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(rename = "type", default)]
    kind: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(rename = "_meta", default)]
    meta: Option<Meta>,
}

#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "terminal-auth", default)]
    terminal_auth: Option<TerminalAuth>,
}

#[derive(Deserialize)]
struct TerminalAuth {
    command: String,
    #[serde(default)]
    args: Vec<String>,
}

/// The terminal logins among `methods` (`initialize`'s `authMethods`; anything but a list is none), each as a whole
/// command: the `_meta` form's own when it has one, else `agent_command` (how fuxx starts the agent) and its `args`.
pub(crate) fn terminal_logins(methods: &Value, agent_command: &[String]) -> Vec<LoginMethod> {
    methods
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|value| serde_json::from_value::<Method>(value.clone()).ok())
        .filter_map(|m| {
            let command = match (
                m.meta.and_then(|meta| meta.terminal_auth),
                m.kind.as_deref(),
            ) {
                (Some(own), _) => std::iter::once(own.command).chain(own.args).collect(),
                (None, Some("terminal")) => agent_command.iter().cloned().chain(m.args).collect(),
                _ => return None,
            };
            Some(LoginMethod {
                id: m.id,
                name: m.name,
                description: m.description,
                command,
            })
        })
        .collect()
}
