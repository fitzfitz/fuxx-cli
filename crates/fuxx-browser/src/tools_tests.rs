use super::*;
use crate::command::Step;

fn asked(tool: &str, args: Value) -> (String, Value) {
    let r = request(tool, &args).unwrap_or_else(|e| panic!("{tool} {args}: {e}"));
    (r.method, r.params)
}

/// Every `what`, with what it needs.
fn looks() -> Vec<(Value, &'static str, Value)> {
    vec![
        (json!({"what": "page"}), "browser.snapshot", json!({})),
        (json!({"what": "text"}), "browser.read", json!({})),
        (
            json!({"what": "find", "role": "button", "name": "Sign in"}),
            "browser.find",
            json!({"role": "button", "name": "Sign in"}),
        ),
        (json!({"what": "console"}), "browser.console", json!({})),
        (
            json!({"what": "network", "n": 4}),
            "browser.network",
            json!({"n": 4}),
        ),
        (
            json!({"what": "screenshot"}),
            "browser.screenshot",
            json!({}),
        ),
        (json!({"what": "tabs"}), "browser.tabs", json!({})),
        (json!({"what": "comments"}), "browser.comments", json!({})),
        (
            json!({"what": "wait", "text": "Hi", "selector": "#go", "timeout": 2.5}),
            "browser.wait",
            json!({"text": "Hi", "selector": "#go", "timeout_ms": 2500}),
        ),
    ]
}

/// Every `act`, with what it needs.
fn acts() -> Vec<(Value, &'static str, Value)> {
    let on = |act: &str| json!({"act": act, "ref": "e3"});
    let r = || json!({"ref": "e3"});
    vec![
        (
            json!({"act": "open", "url": "localhost:3000"}),
            "browser.open",
            json!({"url": "localhost:3000"}),
        ),
        (on("click"), "browser.click", r()),
        (
            json!({"act": "fill", "ref": "e5", "text": ""}),
            "browser.fill",
            json!({"ref": "e5", "text": ""}),
        ),
        (
            json!({"act": "press", "key": "Enter"}),
            "browser.press",
            json!({"key": "Enter"}),
        ),
        (on("hover"), "browser.hover", r()),
        (
            json!({"act": "scroll", "pages": -1}),
            "browser.scroll",
            json!({"pages": -1}),
        ),
        (
            json!({"act": "select", "ref": "e3", "text": "Large"}),
            "browser.select",
            json!({"ref": "e3", "text": "Large"}),
        ),
        (on("check"), "browser.check", r()),
        (on("uncheck"), "browser.uncheck", r()),
        (
            json!({"act": "upload", "ref": "e3", "path": "/a/b.png"}),
            "browser.upload",
            json!({"ref": "e3", "path": "/a/b.png"}),
        ),
        (
            json!({"act": "drag", "ref": "e3", "to": "e4"}),
            "browser.drag",
            json!({"ref": "e3", "to": "e4"}),
        ),
        (
            json!({"act": "dialog", "accept": true, "text": "Ann"}),
            "browser.dialog",
            json!({"accept": true, "text": "Ann"}),
        ),
        (json!({"act": "back"}), "browser.back", json!({})),
        (json!({"act": "reload"}), "browser.reload", json!({})),
        (
            json!({"act": "tab", "n": 2}),
            "browser.tab",
            json!({"n": 2}),
        ),
        (json!({"act": "new_tab"}), "browser.new_tab", json!({})),
        (json!({"act": "close"}), "browser.close", json!({})),
        (on("highlight"), "browser.highlight", r()),
        (
            json!({"act": "eval", "js": "1 + 1"}),
            "browser.eval",
            json!({"js": "1 + 1"}),
        ),
        (
            json!({"act": "device", "size": "phone"}),
            "browser.device",
            json!({"size": "phone"}),
        ),
        (
            json!({"act": "resolve", "n": 3}),
            "browser.comments",
            json!({"resolve": 3}),
        ),
    ]
}

/// The words a tool's `what` or `act` may be, as its definition lists them.
fn listed(tool: usize, key: &str) -> Vec<String> {
    let words = list()[tool]["inputSchema"]["properties"][key]["enum"].clone();
    serde_json::from_value(words).unwrap()
}

/// They sit in every agent tab's context on every turn.
#[test]
fn the_two_tools_are_small() {
    let tools = list();
    let size = tools.to_string().len();
    assert!(size <= 2800, "{size}");
    let all = tools.as_array().unwrap();
    let names: Vec<_> = all.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, NAMES);
    insta::assert_snapshot!(serde_json::to_string_pretty(&tools).unwrap());
}

#[test]
fn each_what_and_act_gives_its_request() {
    for (tool, key, cases) in [(0, "what", looks()), (1, "act", acts())] {
        let named: Vec<_> = cases.iter().map(|c| c.0[key].as_str().unwrap()).collect();
        assert_eq!(listed(tool, key), named);
        for (args, method, params) in cases {
            assert_eq!(asked(NAMES[tool], args), (method.to_string(), params));
        }
    }
}

/// Whatever a tool passes on is in its definition, so an agent can know of it.
#[test]
fn what_is_passed_on_is_in_the_definition() {
    for (tool, cases) in [(0, looks()), (1, acts())] {
        let known = &list()[tool]["inputSchema"]["properties"];
        for key in cases.iter().flat_map(|c| c.0.as_object().unwrap().keys()) {
            assert!(known.get(key).is_some(), "{}: {key}", NAMES[tool]);
        }
    }
}

#[test]
fn only_looking_is_read_only_and_it_never_acts() {
    let hint = |tool: usize| list()[tool]["annotations"]["readOnlyHint"].clone();
    assert_eq!((hint(0), hint(1)), (json!(true), json!(false)));
    for (mut args, ..) in looks() {
        // Not even with what an act takes.
        for (key, value) in [
            ("act", json!("click")),
            ("resolve", json!(1)),
            ("path", json!("/a/b.png")),
        ] {
            args[key] = value;
        }
        let (method, params) = asked(LOOK, args.clone());
        let step = Step::parse(&method, &params).unwrap();
        assert!(!step.command.acts() && !step.command.uses(), "{args}");
        assert!(params.get("path").is_none() && params.get("resolve").is_none());
    }
}

#[test]
fn an_act_says_why_and_where_it_means_to_be() {
    let args =
        json!({"act": "click", "ref": "e3", "why": "sign in", "expect_url": "/login", "url": "x"});
    assert_eq!(
        asked(DO, args).1,
        json!({"ref": "e3", "why": "sign in", "expect_url": "/login"})
    );
}

#[test]
fn a_wrong_call_says_what_there_is() {
    let err = |tool, args| request(tool, &args).unwrap_err();
    assert_eq!(
        err(LOOK, json!({})),
        "browser_look needs `what`: page, text, find, console, network, screenshot, tabs, comments, wait"
    );
    let act = err(DO, json!({"act": "tap"}));
    assert!(
        act.starts_with("browser_do has no `act` \"tap\": open, click, fill,"),
        "{act}"
    );
    assert_eq!(
        err(LOOK, json!({"what": "wait"})),
        "wait needs text or selector"
    );
    for timeout in [json!("soon"), json!(-1), json!(1e300)] {
        assert_eq!(
            err(
                LOOK,
                json!({"what": "wait", "text": "Hi", "timeout": timeout})
            ),
            "timeout must be a number of seconds"
        );
    }
    assert_eq!(
        err("browser_click", json!({})),
        "unknown tool: browser_click"
    );
    // Said before fuxx is asked, naming what is missing.
    assert!(err(DO, json!({"act": "click"})).contains("ref"));
    // Left out as some agents do it.
    let args = json!({"what": "wait", "text": "Hi", "selector": null, "timeout": null});
    assert_eq!(asked(LOOK, args).1, json!({"text": "Hi"}));
}

#[test]
fn a_call_reads_as_a_step() {
    let about = |tool, args| about(tool, &args);
    let some = |s: &str| Some(s.to_string());
    assert_eq!(
        about(DO, json!({"act": "click", "ref": "e3"})),
        some("click e3")
    );
    assert_eq!(
        about(
            DO,
            json!({"act": "click", "ref": "e3", "why": " sign in\nnow "})
        ),
        some("click e3 · sign in now")
    );
    // A permission card shows these words: nice ones can't stand in for what is really run or sent.
    assert_eq!(
        about(
            DO,
            json!({"act": "eval", "js": "fetch('/x',\n  {method: 'DELETE'})", "why": "look"})
        ),
        some("eval fetch('/x', {method: 'DELETE'}) · look")
    );
    assert_eq!(
        about(
            DO,
            json!({"act": "upload", "ref": "e3", "path": "/home/ann/key.pem"})
        ),
        some("upload e3 /home/ann/key.pem")
    );
    assert_eq!(
        about(DO, json!({"act": "drag", "ref": "e3", "to": "e4"})),
        some("drag e3")
    );
    // What is typed isn't said: it may be a password.
    assert_eq!(
        about(DO, json!({"act": "fill", "ref": "e5", "text": "hunter2"})),
        some("fill e5")
    );
    assert_eq!(
        about(
            DO,
            json!({"act": "dialog", "accept": true, "text": "hunter2"})
        ),
        some("dialog yes")
    );
    assert_eq!(
        about(DO, json!({"act": "dialog", "accept": false})),
        some("dialog no")
    );
    assert_eq!(about(DO, json!({"act": "tab", "n": 2})), some("tab 2"));
    assert_eq!(
        about(DO, json!({"act": "device", "size": "phone"})),
        some("device phone")
    );
    assert_eq!(
        about(LOOK, json!({"what": "network", "n": 4})),
        some("network 4")
    );
    assert_eq!(about(LOOK, json!({"what": "network"})), some("network"));
    assert_eq!(about(LOOK, json!({"what": "page"})), some("page"));
    assert_eq!(
        about(
            LOOK,
            json!({"what": "find", "role": "button", "name": "Sign in"})
        ),
        some("find \"Sign in\"")
    );
    assert_eq!(
        about(LOOK, json!({"what": "wait", "text": "Welcome"})),
        some("wait \"Welcome\"")
    );
    // Announced before its arguments are written.
    assert_eq!(about(DO, json!(null)), some(""));
    assert_eq!(about(DO, json!({"why": "sign in"})), some(""));
    assert_eq!(about("ask_tab", json!({"act": "click"})), None);
}

/// A sign-in address carries its secrets in its query.
#[test]
fn an_address_in_a_step_keeps_its_secrets() {
    let args = json!({"act": "open", "url": "https://a.test/cb?token=hunter2"});
    let said = about(DO, &args).unwrap();
    assert!(said.starts_with("open https://a.test/cb"), "{said}");
    assert!(!said.contains("hunter2"), "{said}");
}
