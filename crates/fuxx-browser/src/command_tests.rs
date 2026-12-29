//! Every browser command's parameters, and what a page action answers.

use serde_json::json;

use super::*;

fn parse(method: &str, p: Value) -> Result<BrowserCommand, ApiError> {
    BrowserCommand::parse(method, &p)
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
        Ok(BrowserCommand::Click {
            r#ref: "e3".parse().unwrap()
        })
    );
    // Empty text clears a field.
    assert_eq!(
        parse("browser.fill", json!({"ref": "e5", "text": ""})),
        Ok(BrowserCommand::Fill {
            r#ref: "e5".parse().unwrap(),
            text: s("")
        })
    );
    assert_eq!(
        parse("browser.press", json!({"key": "Enter"})),
        Ok(BrowserCommand::Press { key: s("Enter") })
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
        screenshot_file(Path::new("/tmp/x"), 4, 1_700_000_000_123),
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
