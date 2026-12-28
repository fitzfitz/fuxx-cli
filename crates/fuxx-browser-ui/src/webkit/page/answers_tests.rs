//! What a script's answer becomes.

use serde_json::json;

use super::*;

#[test]
fn answers_become_values() {
    assert_eq!(parse_answer(r#"{"ok":"fuxx"}"#), Ok(json!("fuxx")));
    assert_eq!(
        parse_answer(r#"{"ok":{"a":1,"b":[true,null]}}"#),
        Ok(json!({"a": 1, "b": [true, null]}))
    );
    assert_eq!(parse_answer(r#"{"ok":null}"#), Ok(Value::Null));
    // A function at the top level: `JSON.stringify` leaves `ok` out.
    assert_eq!(parse_answer("{}"), Ok(Value::Null));
    assert_eq!(
        parse_answer(r#"{"error":"ReferenceError: Can't find variable: nope"}"#),
        Err("the script failed: ReferenceError: Can't find variable: nope".to_string())
    );
    assert!(
        parse_answer("not json")
            .unwrap_err()
            .starts_with("the page's answer")
    );
    assert!(
        parse_answer("[1]")
            .unwrap_err()
            .starts_with("the page's answer")
    );
}

#[test]
fn only_a_syntax_error_is_retried_as_statements() {
    let exception = 4; // WKErrorJavaScriptExceptionOccurred
    let syntax = Some("SyntaxError: Unexpected keyword 'const'");
    assert!(did_not_parse("WKErrorDomain", exception, syntax));
    // The script ran and threw outside fuxx's try (a page patched JSON.stringify): never again.
    assert!(!did_not_parse(
        "WKErrorDomain",
        exception,
        Some("Error: patched")
    ));
    assert!(!did_not_parse("WKErrorDomain", exception, None));
    // Other WebKit errors (the web view went away, an unsupported result type).
    assert!(!did_not_parse("WKErrorDomain", 1, syntax));
    assert!(!did_not_parse("WKErrorDomain", 5, syntax));
    assert!(!did_not_parse("NSURLErrorDomain", exception, syntax));
}

/// A script's text can be megabytes: reading it holds nothing up, and it is the same answer.
#[test]
fn a_long_answer_is_read_on_another_thread() {
    for length in [10, 200_000] {
        let text = "é".repeat(length);
        let said = NSString::from_str(&json!({ "ok": text }).to_string());
        let (tx, rx) = oneshot::channel();
        let slot: Slot<Value> = Rc::new(Cell::new(Some(tx)));
        answer_script(&slot, Some(&said), None);
        assert_eq!(futures::executor::block_on(rx), Ok(Ok(json!(text))));
    }
    let (tx, rx) = oneshot::channel();
    let here = std::thread::current().id();
    answer_from(&Rc::new(Cell::new(Some(tx))), move || {
        Ok(std::thread::current().id() != here)
    });
    assert_eq!(futures::executor::block_on(rx), Ok(Ok(true)));
}
