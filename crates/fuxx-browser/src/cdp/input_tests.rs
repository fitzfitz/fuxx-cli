//! What a click, a wheel and a key are to Chrome.

use serde_json::json;

use super::*;

const NONE: Mods = Mods {
    cmd: false,
    ctrl: false,
    alt: false,
    shift: false,
};
const CMD: Mods = Mods { cmd: true, ..NONE };
const ALT: Mods = Mods { alt: true, ..NONE };

#[test]
fn a_click_is_a_press_and_a_release() {
    let down = mouse(Mouse::Down, (10.0, 20.5), Some(0), 2, ALT);
    assert_eq!(down.method, "Input.dispatchMouseEvent");
    assert_eq!(
        down.params,
        json!({"type": "mousePressed", "x": 10.0, "y": 20.5, "button": "left", "buttons": 1, "clickCount": 2, "modifiers": 1})
    );
    let up = mouse(Mouse::Up, (10.0, 20.5), Some(1), 1, NONE);
    assert_eq!(
        (
            &up.params["type"],
            &up.params["button"],
            &up.params["buttons"]
        ),
        (&json!("mouseReleased"), &json!("right"), &json!(0))
    );
    // A move with the button held is a drag.
    let drag = mouse(Mouse::Move, (1.0, 2.0), Some(0), 0, NONE);
    assert_eq!(
        (
            &drag.params["type"],
            &drag.params["button"],
            &drag.params["buttons"]
        ),
        (&json!("mouseMoved"), &json!("left"), &json!(1))
    );
    let over = mouse(Mouse::Move, (1.0, 2.0), None, 0, NONE);
    assert_eq!(over.params["button"], "none");
}

#[test]
fn a_wheel_says_how_far() {
    let wheel = mouse(
        Mouse::Wheel { dx: 0.0, dy: 40.0 },
        (5.0, 5.0),
        None,
        0,
        NONE,
    );
    assert_eq!(
        (&wheel.params["type"], &wheel.params["deltaY"]),
        (&json!("mouseWheel"), &json!(40.0))
    );
}

/// A key pressed, as it goes to the page: (type, key, code, Windows' number, text).
fn pressed(name: &str, text: Option<&str>, held: Mods) -> (String, String, String, i64, Value) {
    let call = key(name, text, held, true);
    assert_eq!(call.method, "Input.dispatchKeyEvent");
    let p = call.params;
    let word = |k: &str| p[k].as_str().unwrap_or_default().to_string();
    (
        word("type"),
        word("key"),
        word("code"),
        p["windowsVirtualKeyCode"].as_i64().unwrap(),
        p["text"].clone(),
    )
}

#[test]
fn a_letter_types_itself_and_a_named_key_does_its_work() {
    let is = |t: &str, k: &str, c: &str, n: i64, text: Value| {
        (t.to_string(), k.to_string(), c.to_string(), n, text)
    };
    assert_eq!(
        pressed("a", Some("a"), NONE),
        is("keyDown", "a", "KeyA", 65, json!("a"))
    );
    let shift = Mods {
        shift: true,
        ..NONE
    };
    assert_eq!(
        pressed("a", Some("A"), shift),
        is("keyDown", "A", "KeyA", 65, json!("A"))
    );
    assert_eq!(
        pressed("1", Some("!"), shift),
        is("keyDown", "!", "Digit1", 49, json!("!"))
    );
    // ⌥G types ©.
    assert_eq!(
        pressed("g", Some("©"), ALT),
        is("keyDown", "©", "KeyG", 71, json!("©"))
    );
    assert_eq!(
        pressed("enter", None, NONE),
        is("keyDown", "Enter", "Enter", 13, json!("\r"))
    );
    assert_eq!(
        pressed("escape", None, NONE),
        is("rawKeyDown", "Escape", "Escape", 27, Value::Null)
    );
    assert_eq!(
        pressed("left", None, NONE),
        is("rawKeyDown", "ArrowLeft", "ArrowLeft", 37, Value::Null)
    );
    assert_eq!(
        pressed("space", Some(" "), NONE),
        is("keyDown", " ", "Space", 32, json!(" "))
    );
    // A shortcut types nothing, though the keyboard gives it a letter.
    assert_eq!(
        pressed("a", Some("a"), CMD),
        is("rawKeyDown", "a", "KeyA", 65, Value::Null)
    );
    // A letter of another keyboard has no place on this one.
    assert_eq!(
        pressed("é", Some("é"), NONE),
        is("keyDown", "é", "", 0, json!("é"))
    );
}

#[test]
fn a_key_that_comes_up_types_nothing() {
    let up = key("a", Some("a"), NONE, false).params;
    assert_eq!((&up["type"], &up["text"]), (&json!("keyUp"), &Value::Null));
    assert_eq!(up["commands"], Value::Null);
}

/// Chrome has no menu bar here, so what macOS's own keys do in a field is told with the key.
#[test]
fn macos_s_editing_keys_edit() {
    let does = |name: &str, held: Mods| key(name, None, held, true).params["commands"].clone();
    let shift = |held: Mods| Mods {
        shift: true,
        ..held
    };
    let ctrl = Mods { ctrl: true, ..NONE };
    for (name, held, command) in [
        ("a", CMD, "selectAll"),
        ("z", CMD, "undo"),
        ("z", shift(CMD), "redo"),
        ("left", CMD, "moveToLeftEndOfLine"),
        ("left", ALT, "moveWordLeft"),
        ("right", shift(ALT), "moveWordRightAndModifySelection"),
        ("up", CMD, "moveToBeginningOfDocument"),
        ("backspace", ALT, "deleteWordBackward"),
        ("backspace", CMD, "deleteToBeginningOfLine"),
        ("k", ctrl, "deleteToEndOfParagraph"),
        ("a", ctrl, "moveToBeginningOfParagraph"),
        ("e", ctrl, "moveToEndOfParagraph"),
    ] {
        assert_eq!(does(name, held), json!([command]), "{name} {held:?}");
    }
    assert_eq!(does("a", NONE), Value::Null);
    assert_eq!(does("t", CMD), Value::Null);
}

#[test]
fn words_come_whole() {
    let call = typed("日本");
    assert_eq!(
        (call.method, call.params),
        ("Input.insertText", json!({"text": "日本"}))
    );
    let call = composing("にほ", 1..2);
    assert_eq!(call.method, "Input.imeSetComposition");
    assert_eq!(
        call.params,
        json!({"text": "にほ", "selectionStart": 1, "selectionEnd": 2})
    );
}

#[test]
fn a_click_lands_where_it_is_seen() {
    let fit = |shown, page, zoom| Fit { shown, page, zoom };
    // It fills its tab: a point is a pixel of the page's.
    let whole = fit((800.0, 600.0), (800.0, 600.0), 1.0);
    assert_eq!(whole.to_page((10.0, 20.5)), Some((10.0, 20.5)));
    assert_eq!(whole.place(), ((0.0, 0.0), (800.0, 600.0)));
    // Zoomed to twice, it still fills it, and half as much of it shows.
    let zoomed = fit((800.0, 600.0), (400.0, 300.0), 2.0);
    assert_eq!(zoomed.to_page((800.0, 300.0)), Some((400.0, 150.0)));
    // A page smaller than its tab is in its middle, never stretched; beside it is nothing.
    let phone = fit((800.0, 600.0), (400.0, 500.0), 1.0);
    assert_eq!(phone.place(), ((200.0, 50.0), (400.0, 500.0)));
    assert_eq!(phone.to_page((200.0, 50.0)), Some((0.0, 0.0)));
    assert_eq!(phone.to_page((199.0, 300.0)), None);
    assert_eq!(phone.to_page((400.0, 551.0)), None);
    // One larger than its tab is made small enough, its sides as they were.
    let tablet = fit((500.0, 600.0), (1000.0, 800.0), 1.0);
    assert_eq!(tablet.place(), ((0.0, 100.0), (500.0, 400.0)));
    assert_eq!(tablet.to_page((250.0, 300.0)), Some((500.0, 400.0)));
    assert_eq!(tablet.to_tab((500.0, 400.0)), (250.0, 300.0));
    assert_eq!(tablet.by_page((10.0, -20.0)), (20.0, -40.0));
    // Dragged out of it, the mouse is still somewhere.
    assert_eq!(phone.toward((100.0, 300.0)), (-100.0, 250.0));
    // Before anything is there, nothing is hit.
    assert_eq!(fit((0.0, 0.0), (0.0, 0.0), 1.0).to_page((0.0, 0.0)), None);
}
