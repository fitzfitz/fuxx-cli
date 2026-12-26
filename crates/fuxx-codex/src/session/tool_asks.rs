//! A tool of a tool server: its step, how a thread is given a server, and Codex's ask before one runs (an elicitation
//! whose `_meta` says `mcp_tool_call`). Owns: that ask's form both ways. Must not: hold asks (`asks` does).

use super::asks::Ask;
use super::items::{empty_call, text};
use fuxx_acp::{
    PermKind, PermOption, PermissionAsk, RpcId, ToolCall, ToolCallId, ToolKind, ToolServer,
};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// A thread's `config` with `server` beside your own `config.toml`'s.
pub(super) fn config(server: &ToolServer) -> Value {
    let env: Map<String, Value> = server
        .env
        .iter()
        .map(|(name, value)| (name.clone(), json!(value)))
        .collect();
    json!({"mcp_servers": {&server.name: {
        "command": server.command,
        "args": server.args,
        "env": env,
        "tool_timeout_sec": server.call_limit.as_secs(),
    }}})
}

/// A tool call (`mcpToolCall`) as a step: "fuxx_tabs ask_tab".
pub(super) fn tool_call(item: &Value) -> ToolCall {
    named(
        &text(item, "id"),
        &text(item, "server"),
        &text(item, "tool"),
        &item["arguments"],
    )
}

fn named(id: &str, server: &str, tool: &str, args: &Value) -> ToolCall {
    ToolCall {
        title: format!("{server} {tool}"),
        kind: ToolKind::Other(server.to_string()),
        raw_input: (!args.is_null()).then(|| args.to_string()),
        ..empty_call(id)
    }
}

/// What a finished tool call said: its text, else why it failed.
pub(super) fn said(item: &Value) -> Option<String> {
    let words: Vec<&str> = item["result"]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["text"].as_str())
        .collect();
    match words.is_empty() {
        true => item["error"]["message"].as_str().map(String::from),
        false => Some(words.join("\n")),
    }
}

/// The permission an elicitation asks for; none when it is a form of the server's own.
pub(super) fn ask(
    id: &RpcId,
    params: &Value,
    running: &HashMap<String, ToolCall>,
) -> Option<(PermissionAsk, Ask)> {
    let meta = &params["_meta"];
    if meta["codex_approval_kind"] != "mcp_tool_call" {
        return None;
    }
    let asked = named(
        "",
        &text(params, "serverName"),
        &text(meta, "tool_name"),
        &meta["tool_params"],
    );
    // Its step is there already: the item starts before Codex asks.
    let step = running
        .values()
        .find(|call| call.title == asked.title && call.raw_input == asked.raw_input);
    let call = ToolCall {
        id: step.map_or(ToolCallId(id.to_string()), |s| s.id.clone()),
        ..asked
    };
    let accept = json!({"action": "accept", "content": {}});
    let mut offered = vec![(PermKind::AllowOnce, "Allow", accept.clone())];
    if meta["persist"]
        .as_array()
        .is_some_and(|p| p.iter().any(|w| w == "session"))
    {
        let mut always = accept;
        always["_meta"] = json!({"persist": "session"});
        offered.push((PermKind::AllowAlways, "Allow for this session", always));
    }
    offered.push((
        PermKind::RejectOnce,
        "Decline",
        json!({"action": "decline"}),
    ));
    let options = offered
        .iter()
        .map(|(kind, name, _)| PermOption {
            id: name.to_string(),
            name: name.to_string(),
            kind: kind.clone(),
        })
        .collect();
    let answers = offered.into_iter().map(|(k, _, v)| (k, v)).collect();
    let ask = PermissionAsk {
        ask: id.clone(),
        call,
        options,
    };
    Some((ask, Ask::Tool(answers)))
}
