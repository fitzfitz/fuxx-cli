//! Which keys a page gets, and as what.

use serde_json::{Value, json};

use super::*;

/// `keys` as GPUI writes them (`cmd-a`), typing `types`.
fn pressed(keys: &str, types: Option<&str>) -> Does {
    let mut key = Keystroke::parse(keys).unwrap();
    key.key_char = types.map(str::to_string);
    down(&key, false)
}

/// Each call's kind, text and editing command.
fn told(calls: &[Call]) -> Vec<(String, Value, Value)> {
    let each = calls.iter().map(|call| {
        let p = &call.params;
        let kind = p["type"].as_str().unwrap_or_default().to_string();
        (kind, p["text"].clone(), p["commands"].clone())
    });
    each.collect()
}

fn goes(does: Does) -> Vec<(String, Value, Value)> {
    let Does::Goes(calls) = does else {
        panic!("{does:?}")
    };
    told(&calls)
}

#[test]
fn keys_go_where_they_belong() {
    let typed = |text: &str| vec![("keyDown".to_string(), json!(text), Value::Null)];
    assert_eq!(goes(pressed("a", Some("a"))), typed("a"));
    assert_eq!(goes(pressed("alt-g", Some("©"))), typed("©"));
    // A shortcut edits as it does everywhere on a Mac, types nothing, and is let go of at once.
    let edits = |command: &str| {
        vec![
            ("rawKeyDown".to_string(), Value::Null, json!([command])),
            ("keyUp".to_string(), Value::Null, Value::Null),
        ]
    };
    assert_eq!(goes(pressed("cmd-a", None)), edits("selectAll"));
    assert_eq!(goes(pressed("cmd-z", None)), edits("undo"));
    assert_eq!(goes(pressed("cmd-shift-z", None)), edits("redo"));
    // One only the page knows is still its own.
    assert_eq!(goes(pressed("cmd-k", None))[0].0, "rawKeyDown");
    // The clipboard's are the page's to hear of first.
    assert!(matches!(pressed("cmd-c", None), Does::Copies(calls) if calls.len() == 2));
    assert!(matches!(pressed("cmd-x", None), Does::Cuts(calls) if calls.len() == 2));
    assert!(matches!(pressed("cmd-v", None), Does::Pastes(calls) if calls.len() == 2));
    assert!(matches!(pressed("cmd-shift-v", None), Does::Pastes(_)));
    assert!(matches!(pressed("cmd-shift-c", None), Does::Goes(_)));
    assert_eq!(pressed("cmd-`", None), Does::Stays);
}

#[test]
fn a_key_that_is_held_says_so() {
    let key = Keystroke::parse("left").unwrap();
    let Does::Goes(calls) = down(&key, true) else {
        panic!("the page's")
    };
    assert_eq!(calls[0].params["autoRepeat"], json!(true));
    assert_eq!(up(&key).params["type"], json!("keyUp"));
}

#[test]
fn a_modifier_alone_is_a_key_too() {
    let shift = Modifiers::shift();
    let down = held(Modifiers::none(), shift);
    let names = |calls: &[Call]| {
        let each = calls
            .iter()
            .map(|c| (c.params["type"].clone(), c.params["key"].clone()));
        each.collect::<Vec<_>>()
    };
    assert_eq!(names(&down), [(json!("rawKeyDown"), json!("Shift"))]);
    assert_eq!(names(&held(shift, shift)), []);
    let both = held(shift, Modifiers::command());
    assert_eq!(
        names(&both),
        [
            (json!("keyUp"), json!("Shift")),
            (json!("rawKeyDown"), json!("Meta"))
        ]
    );
}
