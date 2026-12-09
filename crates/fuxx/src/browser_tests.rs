use super::*;
use serde_json::{Value, json};

#[test]
fn only_the_person_s_open_takes_the_keyboard() {
    assert_eq!(front_order(true), FrontOrder::TakeKeyboard);
    assert_eq!(front_order(false), FrontOrder::KeepKeyboard);
}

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
fn a_load_that_never_left_the_blank_page_failed() {
    let url = "http://localhost:3000/";
    let failed = Some(format!("the page failed to load: {url}"));
    assert_eq!(load_error(Some(url), "", false, None), failed);
    assert_eq!(load_error(Some(url), "about:blank", false, None), failed);
    // Still loading, or nothing asked for yet: no verdict.
    assert_eq!(load_error(Some(url), "", true, None), None);
    assert_eq!(load_error(None, "", false, None), None);
    // A page arrived (even after a redirect elsewhere).
    assert_eq!(
        load_error(Some(url), "http://localhost:3000/login", false, None),
        None
    );
}

#[test]
fn a_failed_navigation_gives_its_reason() {
    let url = "http://localhost:3000/";
    let refused = Some("Could not connect to the server.");
    let failed = Some("the page failed to load: Could not connect to the server.".to_string());
    // The old page is still showing: only WebKit's reason tells.
    assert_eq!(
        load_error(Some(url), "https://example.com/", false, refused),
        failed
    );
    assert_eq!(load_error(Some(url), "", false, refused), failed);
    // Not while something is still loading (a redirect or the next try).
    assert_eq!(
        load_error(Some(url), "https://example.com/", true, refused),
        None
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

#[test]
fn the_browser_window_s_own_shortcuts() {
    assert_eq!(
        window_key("w", true, false, false, false),
        Some(WindowKey::Close)
    );
    assert_eq!(
        window_key("W", true, false, false, false),
        Some(WindowKey::Close)
    );
    assert_eq!(
        window_key("z", true, false, false, false),
        Some(WindowKey::Undo)
    );
    assert_eq!(
        window_key("Z", true, true, false, false),
        Some(WindowKey::Redo)
    );
    assert_eq!(
        window_key("z", true, true, false, false),
        Some(WindowKey::Redo)
    );
    // ⌘= / ⌘+ / ⌘- / ⌘0 are the terminals' font size (an app-wide menu action): the browser
    // window takes them and does nothing.
    for key in ["=", "+", "-", "0"] {
        assert_eq!(
            window_key(key, true, false, false, false),
            Some(WindowKey::FontSize),
            "{key}"
        );
    }
    assert_eq!(
        window_key("+", true, true, false, false),
        Some(WindowKey::FontSize)
    );
    assert_eq!(window_key("-", true, false, true, false), None);
    assert_eq!(window_key("0", false, false, false, false), None);
    // ⌘L: the address field, as in Safari.
    assert_eq!(
        window_key("l", true, false, false, false),
        Some(WindowKey::FocusAddress)
    );
    assert_eq!(window_key("l", true, true, false, false), None);
    assert_eq!(window_key("l", false, false, false, false), None);
    // Not with another modifier, nor without ⌘; other keys go on to the page and menus.
    assert_eq!(window_key("w", true, true, false, false), None);
    assert_eq!(window_key("w", true, false, true, false), None);
    assert_eq!(window_key("z", true, false, false, true), None);
    assert_eq!(window_key("w", false, false, false, false), None);
    assert_eq!(window_key("c", true, false, false, false), None);
    assert_eq!(window_key("q", true, false, false, false), None);
}

#[test]
fn shortcuts_read_the_key_as_the_menus_do() {
    // A layout that types Latin letters: the key's own letter, wherever it sits (AZERTY
    // has W where a U.S. keyboard has Z, and Z where it has W).
    assert_eq!(shortcut_letter(Some("w"), KEY_W), Some('w'));
    assert_eq!(shortcut_letter(Some("w"), KEY_Z), Some('w'));
    assert_eq!(shortcut_letter(Some("z"), KEY_W), Some('z'));
    assert_eq!(shortcut_letter(Some("Z"), KEY_Z), Some('z'));
    assert_eq!(shortcut_letter(Some(","), KEY_W), Some(','));
    // Another script (Russian, Greek…): the letter at that place on a U.S. keyboard, as
    // the menus fall back to, so ⌘W never reaches fuxx's Close Tab.
    assert_eq!(shortcut_letter(Some("ц"), KEY_W), Some('w'));
    assert_eq!(shortcut_letter(Some("я"), KEY_Z), Some('z'));
    assert_eq!(shortcut_letter(Some("ж"), 0x29), None);
    assert_eq!(shortcut_letter(None, KEY_W), Some('w'));
    // The font-size keys, in a script that has no `=`, `-` or `0` of its own.
    assert_eq!(shortcut_letter(Some("ж"), KEY_EQUAL), Some('='));
    assert_eq!(shortcut_letter(None, KEY_MINUS), Some('-'));
    assert_eq!(shortcut_letter(Some(""), KEY_ZERO), Some('0'));
    assert_eq!(shortcut_letter(Some(""), KEY_Z), Some('z'));
    // ⌘L, in a script with no L of its own.
    assert_eq!(shortcut_letter(Some("д"), KEY_L), Some('l'));
}

#[test]
fn timeouts_answer_with_the_exact_text() {
    use futures::executor::block_on;
    // A script WebKit never answers (its sender is kept, never used) and a limit that has
    // passed.
    let (_never, answer) = oneshot::channel::<Result<Value, String>>();
    let late = block_on(answer_before(
        answer,
        future::ready(()),
        Duration::from_secs(10),
    ));
    assert_eq!(late, Err("the page didn't answer in 10 s".to_string()));
    assert_eq!(
        didnt_answer(Duration::from_secs(30)),
        "the page didn't answer in 30 s"
    );
    // An answer that came first wins, even when the limit has passed too.
    let (tx, answer) = oneshot::channel();
    tx.send(Ok(json!(1))).unwrap();
    let first = block_on(answer_before(
        answer,
        future::ready(()),
        Duration::from_secs(10),
    ));
    assert_eq!(first, Ok(json!(1)));
    // The request dropped unanswered: the browser is gone.
    let (tx, answer) = oneshot::channel::<Result<Value, String>>();
    drop(tx);
    let gone = block_on(answer_before(
        answer,
        future::pending(),
        Duration::from_secs(10),
    ));
    assert_eq!(gone, Err(CLOSED.to_string()));
}

#[test]
fn png_size_reads_the_header() {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend_from_slice(&1100u32.to_be_bytes());
    png.extend_from_slice(&800u32.to_be_bytes());
    assert_eq!(png_size(&png), Some((1100, 800)));
    assert_eq!(png_size(&png[..20]), None);
    assert_eq!(png_size(b"GIF89a and then some more bytes"), None);
}
