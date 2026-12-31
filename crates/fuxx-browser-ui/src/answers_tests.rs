//! What a script's answer becomes, and who hears that there will be none.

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

/// A script's text can be megabytes: reading it holds nothing up, and it is the same answer.
#[test]
fn a_long_answer_is_read_on_another_thread() {
    for length in [10, 200_000] {
        let text = "é".repeat(length);
        let said = json!({ "ok": text }).to_string();
        let (tx, rx) = oneshot::channel();
        let slot: Slot<Value> = Rc::new(Cell::new(Some(tx)));
        answer_text(&slot, Ok(said));
        assert_eq!(futures::executor::block_on(rx), Ok(Ok(json!(text))));
    }
    let (tx, rx) = oneshot::channel();
    let here = std::thread::current().id();
    answer_from(&Rc::new(Cell::new(Some(tx))), move || {
        Ok(std::thread::current().id() != here)
    });
    assert_eq!(futures::executor::block_on(rx), Ok(Ok(true)));
}

#[test]
fn a_page_that_goes_answers_what_waits() {
    let pending = Pending::default();
    let (answered, first) = pending.pend::<u8>();
    let (waiting, second) = pending.pend::<u8>();
    answer(&answered, Ok(1));
    pending.give_up();
    answer(&waiting, Ok(2));
    assert_eq!(futures::executor::block_on(first), Ok(Ok(1)));
    assert_eq!(
        futures::executor::block_on(second),
        Ok(Err(CLOSED.to_string()))
    );
}

/// Whoever asked has waited long enough and gone: what it asked for is not to be done any more.
#[test]
fn an_answer_is_wanted_until_the_one_who_asked_is_gone() {
    let pending = Pending::default();
    let (slot, rx) = pending.pend::<Value>();
    assert!(is_wanted(&slot));
    drop(rx);
    assert!(!is_wanted(&slot));
    let (slot, rx) = pending.pend::<Value>();
    answer(&slot, Ok(json!(1)));
    assert!(!is_wanted(&slot), "answered");
    assert_eq!(futures::executor::block_on(rx), Ok(Ok(json!(1))));
}
