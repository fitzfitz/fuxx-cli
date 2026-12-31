//! Every browser command's parameters, and what a page action answers.

use serde_json::json;

use super::*;
use crate::dialog::Reply;
use crate::drive::Scroll;

fn parse(method: &str, p: Value) -> Result<BrowserCommand, ApiError> {
    BrowserCommand::parse(method, &p)
}

fn e(text: &str) -> Ref {
    text.parse().unwrap()
}

#[test]
fn wait_needs_text_or_selector() {
    for neither in [
        json!({}),
        json!({"text": ""}),
        json!({"text": null, "selector": ""}),
        json!({"timeout_ms": 1000}),
    ] {
        let e = parse("browser.wait", neither.clone()).unwrap_err();
        assert_eq!(
            (e.code, e.message.as_str()),
            ("bad_request", "wait needs text or selector"),
            "{neither}"
        );
    }
    let wait = |text: Option<&str>, selector: Option<&str>, secs: u64| BrowserCommand::Wait {
        text: text.map(str::to_string),
        selector: selector.map(str::to_string),
        limit: Duration::from_secs(secs),
    };
    assert_eq!(
        parse("browser.wait", json!({"text": "Hi"})),
        Ok(wait(Some("Hi"), None, 30))
    );
    assert_eq!(
        parse(
            "browser.wait",
            json!({"selector": "#go", "timeout_ms": 5000})
        ),
        Ok(wait(None, Some("#go"), 5))
    );
    assert_eq!(
        parse("browser.wait", json!({"text": "a", "selector": "b"})),
        Ok(wait(Some("a"), Some("b"), 30))
    );
    // At most 300 s.
    assert_eq!(
        parse("browser.wait", json!({"text": "a", "timeout_ms": 900_000})),
        Ok(wait(Some("a"), None, 300))
    );
    for bad in [json!("5"), json!(-1), json!(1.5)] {
        let p = json!({"text": "a", "timeout_ms": bad});
        assert_eq!(parse("browser.wait", p).unwrap_err().code, "bad_request");
    }
    assert_eq!(
        parse("browser.wait", json!({"text": 3})).unwrap_err().code,
        "bad_request"
    );
}

#[test]
fn browser_methods_take_their_params() {
    let s = str::to_string;
    assert_eq!(
        parse(
            "browser.open",
            json!({"url": "localhost:3000", "target": "s2"})
        ),
        Ok(BrowserCommand::Open {
            url: s("localhost:3000")
        })
    );
    assert_eq!(
        parse("browser.click", json!({"ref": "e3"})),
        Ok(BrowserCommand::Act(Act::Click(e("e3"))))
    );
    // Empty text clears a field.
    assert_eq!(
        parse("browser.fill", json!({"ref": "e5", "text": ""})),
        Ok(BrowserCommand::Act(Act::Fill(e("e5"), s(""))))
    );
    assert_eq!(
        parse("browser.press", json!({"key": "Enter"})),
        Ok(BrowserCommand::Act(Act::Press(s("Enter"))))
    );
    assert_eq!(
        parse("browser.eval", json!({"js": "document.title"})),
        Ok(BrowserCommand::Eval {
            js: s("document.title")
        })
    );
    for (method, command) in [
        ("browser.snapshot", BrowserCommand::Snapshot),
        ("browser.read", BrowserCommand::Read),
        ("browser.url", BrowserCommand::Url),
        ("browser.back", BrowserCommand::Back),
        ("browser.reload", BrowserCommand::Reload),
        ("browser.close", BrowserCommand::Close),
        (
            "browser.screenshot",
            BrowserCommand::Screenshot { path: None },
        ),
    ] {
        assert_eq!(parse(method, json!({"caller": 3})), Ok(command), "{method}");
    }
    for (method, missing) in [
        ("browser.open", json!({})),
        ("browser.click", json!({})),
        ("browser.fill", json!({"ref": "e5"})),
        ("browser.fill", json!({"text": "x"})),
        ("browser.press", json!({})),
        ("browser.eval", json!({"js": 1})),
    ] {
        let e = parse(method, missing.clone()).unwrap_err();
        assert_eq!(e.code, "bad_request", "{method} {missing}");
    }
    let e = parse("browser.forward", json!({})).unwrap_err();
    assert_eq!(e.code, "unknown_method");
    assert!(e.message.contains("browser.forward"), "{}", e.message);
}

#[test]
fn an_agent_s_hands_take_their_params() {
    let act = |a| Ok(BrowserCommand::Act(a));
    let by = |on: Option<&str>, pages| {
        act(Act::Scroll(Scroll::By {
            on: on.map(e),
            pages,
        }))
    };
    let cases = [
        ("hover", json!({"ref": "e2"}), act(Act::Hover(e("e2")))),
        (
            "scroll",
            json!({"ref": "e2"}),
            act(Act::Scroll(Scroll::To(e("e2")))),
        ),
        ("scroll", json!({}), by(None, 1.0)),
        ("scroll", json!({"pages": -0.5}), by(None, -0.5)),
        (
            "scroll",
            json!({"ref": "e2", "pages": 2}),
            by(Some("e2"), 2.0),
        ),
        (
            "select",
            json!({"ref": "e2", "text": "Pro"}),
            act(Act::Select(e("e2"), "Pro".into())),
        ),
        (
            "check",
            json!({"ref": "e2"}),
            act(Act::Check(e("e2"), true)),
        ),
        (
            "uncheck",
            json!({"ref": "e2"}),
            act(Act::Check(e("e2"), false)),
        ),
        (
            "drag",
            json!({"ref": "e2", "to": "e3"}),
            act(Act::Drag {
                from: e("e2"),
                to: e("e3"),
            }),
        ),
        (
            "upload",
            json!({"ref": "e2", "path": "/tmp/a.png"}),
            Ok(BrowserCommand::Upload {
                r#ref: e("e2"),
                path: "/tmp/a.png".into(),
            }),
        ),
        ("console", json!({}), Ok(BrowserCommand::Console)),
        (
            "network",
            json!({}),
            Ok(BrowserCommand::Network { n: None }),
        ),
        (
            "network",
            json!({"n": 3}),
            Ok(BrowserCommand::Network { n: Some(3) }),
        ),
        (
            "device",
            json!({"size": "phone"}),
            Ok(BrowserCommand::Device("phone".parse().ok())),
        ),
        (
            "device",
            json!({"size": "off"}),
            Ok(BrowserCommand::Device(None)),
        ),
        ("cdp", json!({}), Ok(BrowserCommand::Cdp)),
        ("tabs", json!({}), Ok(BrowserCommand::Tabs)),
        ("tab", json!({"n": 2}), Ok(BrowserCommand::Tab { n: 2 })),
        (
            "new_tab",
            json!({}),
            Ok(BrowserCommand::NewTab { url: None }),
        ),
        (
            "new_tab",
            json!({"url": "a.test"}),
            Ok(BrowserCommand::NewTab {
                url: Some("a.test".into()),
            }),
        ),
    ];
    for (word, p, command) in cases {
        assert_eq!(
            parse(&format!("browser.{word}"), p.clone()),
            command,
            "{word} {p}"
        );
    }
}

#[test]
fn what_an_agent_s_hands_can_t_do_is_said() {
    for (word, p, why) in [
        (
            "click",
            json!({"ref": "Sign in"}),
            "a ref is e and a number, as in e12 (take a snapshot to see them)",
        ),
        (
            "scroll",
            json!({"pages": "down"}),
            "pages must be a number, 1 for what is in sight",
        ),
        (
            "scroll",
            json!({"pages": 1e9}),
            "pages must be a number, 1 for what is in sight",
        ),
        (
            "upload",
            json!({"ref": "e2", "path": "a.png"}),
            "path must be a full path: a.png",
        ),
        ("drag", json!({"ref": "e2"}), "to is missing"),
        (
            "tab",
            json!({"n": 0}),
            "n must be a tab's number, from 1 (see tabs)",
        ),
        (
            "network",
            json!({"n": 0}),
            "n must be a request's number, from 1 (see network)",
        ),
        ("device", json!({}), "size is missing"),
        (
            "device",
            json!({"size": "watch"}),
            "a device is phone, tablet, a size such as 1280x720 (50 to 5000 each), or off",
        ),
        (
            "tab",
            json!({}),
            "n must be a tab's number, from 1 (see tabs)",
        ),
    ] {
        let e = parse(&format!("browser.{word}"), p).unwrap_err();
        assert_eq!((e.code, e.message.as_str()), ("bad_request", why), "{word}");
    }
}

#[test]
fn find_looks_for_one_thing() {
    let find = |p| parse("browser.find", p);
    let role = |name: Option<&str>| {
        Ok(BrowserCommand::Find(Find::Role {
            role: "button".into(),
            name: name.map(str::to_string),
        }))
    };
    assert_eq!(find(json!({"role": "button"})), role(None));
    assert_eq!(
        find(json!({"role": "button", "name": "Go", "text": ""})),
        role(Some("Go"))
    );
    for (key, by) in [
        ("text", Find::Text("x".into())),
        ("label", Find::Label("x".into())),
        ("testid", Find::TestId("x".into())),
    ] {
        assert_eq!(find(json!({ key: "x" })), Ok(BrowserCommand::Find(by)));
    }
    for (p, why) in [
        (json!({}), "find needs one of role, text, label and testid"),
        (
            json!({"text": "a", "label": "b"}),
            "find needs one of role, text, label and testid",
        ),
        (json!({"text": "a", "name": "b"}), "name goes with a role"),
    ] {
        assert_eq!(find(p).unwrap_err().message, why);
    }
}

/// While the person has the page, only what leaves it alone goes on.
#[test]
fn what_uses_the_page_waits_for_it() {
    let uses = |word: &str, p| parse(&format!("browser.{word}"), p).unwrap().uses();
    let on = || json!({"ref": "e2"});
    for (word, p) in [
        ("click", on()),
        ("highlight", on()),
        ("scroll", json!({})),
        ("open", json!({"url": "localhost:3000"})),
        ("eval", json!({"js": "1"})),
        ("dialog", json!({"accept": true})),
        ("back", json!({})),
        ("reload", json!({})),
        ("close", json!({})),
        ("device", json!({"size": "phone"})),
    ] {
        assert!(uses(word, p), "{word}");
    }
    for (word, p) in [
        ("snapshot", json!({})),
        ("read", json!({})),
        ("find", json!({"text": "x"})),
        ("screenshot", json!({})),
        ("console", json!({})),
        ("network", json!({"n": 1})),
        ("cdp", json!({})),
        ("wait", json!({"text": "x"})),
        ("tabs", json!({})),
        ("new_tab", json!({})),
        ("comments", json!({})),
    ] {
        assert!(!uses(word, p), "{word}");
    }
}

#[test]
fn a_step_can_expect_its_page_and_say_why() {
    let step = |method: &str, p| Step::parse(method, &p);
    let click = step(
        "browser.click",
        json!({"ref": "e2", "expect_url": "/login", "why": "Sign in"}),
    )
    .unwrap();
    assert_eq!(click.why.as_deref(), Some("Sign in"));
    assert_eq!(click.expects("http://localhost:3000/login?next=/"), Ok(()));
    assert_eq!(
        click.expects("http://localhost:3000/home?token=abcdef0123456789"),
        Err(
            "the page is at http://localhost:3000/home?token=•••, not /login: nothing was done"
                .into()
        )
    );
    let plain = step("browser.click", json!({"ref": "e2", "expect_url": ""})).unwrap();
    assert_eq!(plain.expects("http://a/"), Ok(()));
    let look = step("browser.snapshot", json!({"expect_url": "/login"})).unwrap_err();
    assert_eq!(look.message, "expect_url is for what acts on a page");
    for (method, p) in [
        ("browser.eval", json!({"js": "1"})),
        ("browser.back", json!({})),
        ("browser.reload", json!({})),
        ("browser.upload", json!({"ref": "e1", "path": "/a"})),
    ] {
        let mut p = p;
        p["expect_url"] = json!("x");
        assert!(step(method, p).is_ok(), "{method}");
    }
}

#[test]
fn a_screenshot_goes_where_asked_or_to_a_temp_file() {
    let tmp = std::env::temp_dir();
    let shot = tmp.join("shot.png");
    assert_eq!(
        parse(
            "browser.screenshot",
            json!({"path": shot.display().to_string()})
        ),
        Ok(BrowserCommand::Screenshot { path: Some(shot) })
    );
    assert_eq!(
        parse("browser.screenshot", json!({"path": ""})),
        Ok(BrowserCommand::Screenshot { path: None })
    );
    let relative = parse("browser.screenshot", json!({"path": "shot.png"})).unwrap_err();
    assert_eq!(relative.code, "bad_request");
    let nowhere = tmp.join("fuxx-no-such-folder-5b1e").join("shot.png");
    let e = parse(
        "browser.screenshot",
        json!({"path": nowhere.display().to_string()}),
    )
    .unwrap_err();
    assert_eq!(e.code, "not_found");
    assert!(
        e.message.contains("fuxx-no-such-folder-5b1e"),
        "{}",
        e.message
    );
    assert_eq!(
        screenshot_file(Path::new("/tmp/x"), "s4", 1_700_000_000_123),
        PathBuf::from("/tmp/x/fuxx-browser-s4-1700000000123.png")
    );
}

#[test]
fn page_actions_answer_ok_or_their_error() {
    assert_eq!(action_answer(&json!({"ok": true})), Ok(()));
    assert_eq!(
        action_answer(&json!({"error": "unknown ref e9"})),
        Err("unknown ref e9 (take a new snapshot)".to_string())
    );
    // Other errors (fill, press) pass through as they are.
    assert_eq!(
        action_answer(&json!({"error": "e3 is not a text field"})),
        Err("e3 is not a text field".to_string())
    );
    assert_eq!(
        action_answer(&json!({"error": "unknown key \"F13\" (use Enter, …)"})),
        Err("unknown key \"F13\" (use Enter, …)".to_string())
    );
    assert!(action_answer(&json!(null)).is_err());
    assert!(action_answer(&json!({"ok": false})).is_err());
}

#[test]
fn comments_are_listed_or_one_is_resolved() {
    let asks = |p| parse("browser.comments", p);
    let resolve = |resolve| Ok(BrowserCommand::Comments { resolve });
    assert_eq!(asks(json!({})), resolve(None));
    assert_eq!(asks(json!({"resolve": null})), resolve(None));
    assert_eq!(asks(json!({"resolve": 3})), resolve(Some(3)));
    for bad in [json!("3"), json!(-1), json!(1.5), json!(5_000_000_000_u64)] {
        let e = asks(json!({ "resolve": bad })).unwrap_err();
        assert_eq!(
            (e.code, e.message.as_str()),
            ("bad_request", "resolve must be a comment's number")
        );
    }
}

#[test]
fn a_dialog_s_answer_is_yes_or_no() {
    let dialog = |p| parse("browser.dialog", p);
    let is = |r| Ok(BrowserCommand::Dialog(r));
    assert_eq!(dialog(json!({"accept": true})), is(Reply::Accept(None)));
    assert_eq!(
        dialog(json!({"accept": true, "text": ""})),
        is(Reply::Accept(Some(String::new())))
    );
    assert_eq!(dialog(json!({"accept": false})), is(Reply::Dismiss));
    for (p, why) in [
        (json!({}), "accept must be true or false"),
        (
            json!({"accept": false, "text": "x"}),
            "text goes with accept",
        ),
    ] {
        assert_eq!(dialog(p).unwrap_err().message, why);
    }
}
