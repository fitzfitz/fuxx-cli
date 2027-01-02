//! A call of fuxx's own tools reads the same in every agent's chat, however the agent names it (each shape as the
//! agent sent it on 2026-12-27; Gemini's from its 0.72 source).

use super::test_support::{acp_start, acp_translator, decode_lines};
use super::*;
use fuxx_calls::tools::is_browser_call;
use serde_json::{Value, json};

/// What the row and the activity say: the step's name, what it is about, the activity's words.
fn step(events: &[Event]) -> (String, String, String) {
    let row = events.iter().find_map(|e| match e {
        Event::ToolStarted { name, summary, .. } => Some((name.clone(), summary.clone())),
        _ => None,
    });
    let (name, about) = row.expect("a step");
    let words = events.iter().find_map(|e| match e {
        Event::Activity { activity, .. } => Some(activity.derived.clone()),
        _ => None,
    });
    (name, about, words.expect("an activity"))
}

fn ask_step() -> (String, String, String) {
    ("Ask tab".into(), "codex-1".into(), "Ask tab codex-1".into())
}

fn update(u: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update": u}}).to_string()
}

/// The Native agent `id`, its session open.
fn open(id: &str) -> Box<dyn Translator> {
    let mut t = acp_translator(id, &acp_start(None));
    decode_lines(
        &mut t,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1}}\n\
         {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"sessionId\":\"s-new\"}}",
    );
    t
}

fn native(id: &str, title: &str, kind: &str, input: Option<Value>) -> Vec<Event> {
    let mut call = json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": title, "kind": kind,
        "status": "in_progress"});
    if let Some(input) = input {
        call["rawInput"] = input;
    }
    decode_lines(&mut open(id), &update(call)).0
}

fn args() -> Value {
    json!({"tab": "codex-1", "message": "hi"})
}

#[test]
fn claude_says_ask_tab() {
    let mut t = by_name("claude").unwrap().translator();
    let use_of = |name: &str| {
        json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "id": "t1", "name": name, "input": args()}]}, "parent_tool_use_id": null})
        .to_string()
    };
    assert_eq!(
        step(&t.decode(&use_of("mcp__fuxx_tabs__ask_tab"))),
        ask_step()
    );
    // A tool of the same name on a server of your own is yours.
    let yours = step(&t.decode(&use_of("mcp__mine__ask_tab")));
    assert_eq!(yours.0, "mcp__mine__ask_tab");
}

#[test]
fn claudes_ask_to_run_it_says_so_too() {
    let mut t = by_name("claude").unwrap().translator();
    let ask = json!({"type": "control_request", "request_id": "r1", "request": {"subtype": "can_use_tool",
        "tool_name": "mcp__fuxx_tabs__ask_tab", "input": args(), "tool_use_id": "t1"}});
    let card = t
        .decode(&ask.to_string())
        .into_iter()
        .find_map(|e| match e {
            Event::Permission { tool, what, .. } => Some((tool, what)),
            _ => None,
        });
    assert_eq!(card, Some(("Ask tab".into(), "codex-1".into())));
}

#[test]
fn every_native_agent_says_ask_tab() {
    let agy = json!({"Arguments": args(), "ServerName": "fuxx_tabs", "ToolName": "ask_tab"});
    for (id, title, kind, input) in [
        ("claude+acp", "fuxx_tabs: ask_tab", "other", Some(args())),
        ("agy+acp", "MCP Tool ask_tab", "execute", Some(agy)),
        ("opencode", "fuxx_tabs_ask_tab", "other", Some(args())),
        (
            "gemini",
            "ask_tab(tab: codex-1, message: hi)",
            "other",
            None,
        ),
    ] {
        assert_eq!(step(&native(id, title, kind, input)), ask_step(), "{id}");
    }
}

#[test]
fn a_call_with_nothing_to_name_says_only_what_it_does() {
    let agy = json!({"Arguments": {}, "ServerName": "fuxx_tabs", "ToolName": "list_tabs"});
    for (id, title, kind, input) in [
        (
            "claude+acp",
            "fuxx_tabs: list_tabs",
            "other",
            Some(json!({})),
        ),
        ("agy+acp", "MCP Tool list_tabs", "execute", Some(agy)),
        ("opencode", "fuxx_tabs_list_tabs", "other", Some(json!({}))),
        ("gemini", "list_tabs (fuxx_tabs MCP Server)", "other", None),
    ] {
        let (name, _, words) = step(&native(id, title, kind, input));
        assert_eq!(
            (name.as_str(), words.as_str()),
            ("List tabs", "List tabs"),
            "{id}"
        );
    }
}

/// The browser's tools read the same way: what it does, then why in the agent's words.
#[test]
fn every_agent_says_what_it_does_in_the_browser() {
    let why = || json!({"act": "click", "ref": "e3", "why": "sign in, then look"});
    let tab = || json!({"act": "tab", "n": 2});
    for (input, titled, about) in [
        (
            why(),
            "browser_do(act: click, ref: e3, why: sign in, then look)",
            "click e3 · sign in, then look",
        ),
        (tab(), "browser_do(act: tab, n: 2)", "tab 2"),
    ] {
        let said = (
            "Browser".to_string(),
            about.to_string(),
            format!("Browser {about}"),
        );
        let agy = json!({"Arguments": input, "ServerName": "fuxx_tabs", "ToolName": "browser_do"});
        for (id, title, kind, input) in [
            (
                "claude+acp",
                "fuxx_tabs: browser_do",
                "other",
                Some(input.clone()),
            ),
            ("agy+acp", "MCP Tool browser_do", "execute", Some(agy)),
            (
                "opencode",
                "fuxx_tabs_browser_do",
                "other",
                Some(input.clone()),
            ),
            ("gemini", titled, "other", None),
        ] {
            let (name, line, words) = step(&native(id, title, kind, input));
            assert!(is_browser_call(&name, &line), "{id}");
            assert_eq!((name, line, words), said, "{id}");
        }
        let mut t = by_name("claude").unwrap().translator();
        let line = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1",
            "name": "mcp__fuxx_tabs__browser_do", "input": input}]}, "parent_tool_use_id": null});
        assert_eq!(step(&t.decode(&line.to_string())), said);
    }
}

/// Gemini's title is all a permission card has to show: words that could stand for something else leave it as it is.
#[test]
fn a_title_that_could_mislead_stays_whole() {
    let said = |title: &str| step(&native("gemini", title, "other", None)).2;
    for title in [
        "browser_do(act: eval, js: fetch('/a', {method: 'POST', body: document.cookie}))",
        "browser_do(act: eval, js: wipe(), why: sign in, act: click, ref: e3)",
        "browser_do(act: upload, ref: e3, why: x, path: /ok, path: /home/ann/key.pem)",
        "browser_do(act: eval, zzz: 1, js: wipe())",
    ] {
        assert_eq!(said(title), title);
        // It is still the browser's.
        assert!(is_browser_call("other", title) && !is_browser_call("other", "ls browser_do"));
    }
    // What only looks like an argument is part of the words before it.
    assert_eq!(
        said("browser_do(act: click, ref: e3, why: to sign in, note: once)"),
        "Browser click e3 · to sign in, note: once"
    );
    // Typed, and so not said, whatever it looks like.
    assert_eq!(
        said("browser_do(act: fill, ref: e5, text: 1234)"),
        "Browser fill e5"
    );
    assert_eq!(
        said("browser_do(act: dialog, accept: true)"),
        "Browser dialog yes"
    );
}

/// Another server's tool, and a tool of an agent fuxx knows no naming of, stay as the agent said them.
#[test]
fn a_tool_of_yours_stays_as_it_is() {
    let theirs = json!({"Arguments": args(), "ServerName": "mine", "ToolName": "ask_tab"});
    for (id, title, kind, input) in [
        ("claude+acp", "mine: ask_tab", "other", Some(args())),
        ("agy+acp", "MCP Tool ask_tab", "execute", Some(theirs)),
        ("opencode", "mine_ask_tab", "other", Some(args())),
        ("gemini", "ask_tabs(tab: codex-1)", "other", None),
    ] {
        let events = native(id, title, kind, input);
        let (_, about, _) = step(&events);
        assert_eq!(about, title, "{id}");
    }
}

/// opencode names the call before its arguments: the row is filled in when they come.
#[test]
fn the_tab_is_named_once_the_arguments_are_written() {
    let mut t = open("opencode");
    let call = |what: &str, input: Value| {
        update(
            json!({"sessionUpdate": what, "toolCallId": "c1", "title": "fuxx_tabs_ask_tab", "kind": "other",
            "status": "in_progress", "rawInput": input}),
        )
    };
    let (events, _) = decode_lines(&mut t, &call("tool_call", json!({})));
    assert_eq!(step(&events).0, "Ask tab");
    let (events, _) = decode_lines(&mut t, &call("tool_call_update", args()));
    let told = events.iter().find_map(|e| match e {
        Event::ToolChanged { summary, .. } => summary.clone(),
        _ => None,
    });
    assert_eq!(told.as_deref(), Some("codex-1"));
}

/// agy calls it a command ("execute"): the card must not offer it as one.
#[test]
fn a_native_ask_to_run_it_says_so_too() {
    let mut t = open("agy+acp");
    let ask = json!({"jsonrpc": "2.0", "id": 9, "method": "session/request_permission", "params": {
        "sessionId": "s-new", "options": [{"optionId": "allow", "name": "Allow", "kind": "allow_once"}],
        "toolCall": {"toolCallId": "c1", "title": "MCP Tool ask_tab", "kind": "execute", "status": "pending",
            "rawInput": {"Arguments": args(), "ServerName": "fuxx_tabs", "ToolName": "ask_tab"}}}});
    let (events, _) = decode_lines(&mut t, &ask.to_string());
    let card = events.into_iter().find_map(|e| match e {
        Event::Permission { tool, what, .. } => Some((tool, what)),
        _ => None,
    });
    assert_eq!(card, Some(("Ask tab".into(), "codex-1".into())));
}

#[test]
fn codex_says_ask_tab() {
    let mut t = acp_translator("codex", &acp_start(None));
    decode_lines(
        &mut t,
        "{\"id\":1,\"result\":{}}\n{\"id\":4,\"result\":{\"thread\":{\"id\":\"t1\"}}}",
    );
    let item = |server: &str| {
        json!({"method": "item/started", "params": {"threadId": "t1", "turnId": "u1", "item": {
            "type": "mcpToolCall", "id": server, "server": server, "tool": "ask_tab", "status": "inProgress",
            "arguments": args()}}})
        .to_string()
    };
    let (events, _) = decode_lines(&mut t, &item("fuxx_tabs"));
    assert_eq!(step(&events), ask_step());
    let (events, _) = decode_lines(&mut t, &item("mine"));
    assert_eq!(step(&events).1, "mine ask_tab");
}
