use super::*;
use serde_json::json;

#[test]
fn three_tools_kept_short() {
    let tools = list();
    let all = tools.as_array().unwrap();
    let names: Vec<_> = all.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, NAMES);
    let read_only = |n: &str| {
        all.iter().find(|t| t["name"] == n).unwrap()["annotations"]["readOnlyHint"] == true
    };
    assert!(read_only("list_tabs") && read_only("read_tab") && !read_only("ask_tab"));
    // They sit in every agent tab's context on every turn.
    assert!(
        tools.to_string().len() + INSTRUCTIONS.len() < 2200,
        "{}",
        tools.to_string().len()
    );
    insta::assert_snapshot!(serde_json::to_string_pretty(&tools).unwrap());
}

#[test]
fn a_call_becomes_a_request() {
    let r = request("ask_tab", &json!({"tab": "codex-1", "message": "hi"})).unwrap();
    assert_eq!(
        (r.method.as_str(), r.params),
        ("tab.ask", json!({"tab": "codex-1", "message": "hi"}))
    );
    let r = request("read_tab", &json!({"tab": "codex-1", "turns": 2})).unwrap();
    assert_eq!(
        (r.method.as_str(), r.params),
        ("tab.read", json!({"tab": "codex-1", "turns": 2}))
    );
    assert_eq!(
        request("list_tabs", &json!(null)).unwrap().method,
        "tab.list"
    );
}

#[test]
fn bad_arguments_say_what_is_wrong() {
    let err = |name, args| request(name, &args).unwrap_err();
    assert_eq!(
        err("ask_tab", json!({"message": "hi"})),
        "ask_tab needs `tab`, a name from list_tabs"
    );
    assert_eq!(
        err("ask_tab", json!({"tab": "x", "message": "  "})),
        "ask_tab needs a `message`"
    );
    assert_eq!(
        err("read_tab", json!({"tab": "x", "turns": 0})),
        "`turns` must be a whole number from 1"
    );
    assert_eq!(
        err("read_tab", json!({"tab": "x", "turns": "2"})),
        "`turns` must be a whole number from 1"
    );
    assert_eq!(err("send", json!({})), "unknown tool: send");
}

#[test]
fn a_list_reads_as_lines() {
    let tabs = json!({"tabs": [
        {"handle": "fix-retry-logic", "agent": "Codex", "status": "working", "folder": "~/proj/api", "title": "can you fix the retry logic"},
        {"handle": "claude-1", "agent": "Claude", "status": "idle", "folder": "~/proj/cli", "title": null},
    ]});
    assert_eq!(
        reply("list_tabs", &tabs),
        "fix-retry-logic  Codex  working  ~/proj/api  can you fix the retry logic\nclaude-1  Claude  idle  ~/proj/cli"
    );
    assert_eq!(
        reply("list_tabs", &json!({"tabs": []})),
        "No other agent tab is open."
    );
    assert_eq!(reply("ask_tab", &json!({"text": "Three."})), "Three.");
}
