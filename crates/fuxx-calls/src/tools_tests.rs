use super::*;
use serde_json::{Value, json};

#[test]
fn three_tools_kept_short() {
    let tools = list(false);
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
fn the_browser_tools_come_beside_them() {
    let names = |browser| -> Vec<String> {
        let tools = list(browser);
        let all = tools.as_array().unwrap().iter();
        all.map(|t| t["name"].as_str().unwrap().into()).collect()
    };
    assert_eq!(names(false), NAMES);
    assert_eq!(
        names(true),
        [NAMES.as_slice(), &["browser_look", "browser_do"]].concat()
    );
    assert!(has("browser_do", true) && has("ask_tab", false) && !has("browser_do", false));
    assert!(instructions(true).contains("browser_look"));
    assert!(!instructions(false).contains("browser"));
    let r = request("browser_do", &json!({"act": "click", "ref": "e3"})).unwrap();
    assert_eq!(
        (r.method.as_str(), r.params),
        ("browser.click", json!({"ref": "e3"}))
    );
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

#[test]
fn a_call_reads_as_a_step() {
    let step =
        |tool: &str, args: Value| step(tool, &args).map(|s| (s.name, s.about.clone(), s.words()));
    let got = |name, about: &str, words: &str| Some((name, about.to_string(), words.to_string()));
    assert_eq!(
        step("ask_tab", json!({"tab": "codex-1", "message": "hi"})),
        got("Ask tab", "codex-1", "Ask tab codex-1")
    );
    assert_eq!(
        step("read_tab", json!({"tab": " @tab:codex-1 "})),
        got("Read tab", "codex-1", "Read tab codex-1")
    );
    assert_eq!(
        step("list_tabs", json!({})),
        got("List tabs", "", "List tabs")
    );
    assert_eq!(
        step(
            "browser_do",
            json!({"act": "click", "ref": "e3", "why": "sign in"})
        ),
        got(
            "Browser",
            "click e3 · sign in",
            "Browser click e3 · sign in"
        )
    );
    assert!(is_step("Browser"));
    // Announced before its arguments are written.
    assert_eq!(
        step("browser_do", json!(null)),
        got("Browser", "", "Browser")
    );
    assert_eq!(step("ask_tab", json!(null)), got("Ask tab", "", "Ask tab"));
    assert_eq!(step("close_tab", json!({"tab": "codex-1"})), None);
}
