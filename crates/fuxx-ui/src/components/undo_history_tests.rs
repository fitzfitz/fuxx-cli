use super::*;

/// Types `word` into `text` one character at a time, recording each.
fn type_in(h: &mut UndoHistory<String>, text: &mut String, word: &str) {
    for c in word.chars() {
        h.record(text.clone(), EditKind::Typed(c));
        text.push(c);
    }
}

#[test]
fn typing_a_word_undoes_as_one_step() {
    let mut h = UndoHistory::default();
    let mut text = String::new();
    type_in(&mut h, &mut text, "hello world");
    assert_eq!(h.undo(text.clone()).as_deref(), Some("hello "));
    assert_eq!(h.undo("hello ".into()).as_deref(), Some("hello"));
    assert_eq!(h.undo("hello".into()).as_deref(), Some(""));
    assert_eq!(h.undo(String::new()), None);
}

#[test]
fn paste_is_one_step() {
    let mut h = UndoHistory::default();
    let mut text = String::new();
    type_in(&mut h, &mut text, "ab");
    h.record(text.clone(), EditKind::Paste);
    text.push_str("cd");
    h.record(text.clone(), EditKind::Paste);
    text.push_str("ef");
    assert_eq!(h.undo(text.clone()).as_deref(), Some("abcd"));
    assert_eq!(h.undo("abcd".into()).as_deref(), Some("ab"));
}

#[test]
fn redo_after_undo() {
    let mut h = UndoHistory::default();
    let mut text = String::new();
    type_in(&mut h, &mut text, "hi");
    let back = h.undo(text.clone()).unwrap();
    assert_eq!(back, "");
    assert_eq!(h.redo(back).as_deref(), Some("hi"));
    assert_eq!(h.redo("hi".into()), None);
}

#[test]
fn a_new_edit_drops_redo() {
    let mut h = UndoHistory::default();
    let mut text = String::new();
    type_in(&mut h, &mut text, "hi");
    let back = h.undo(text.clone()).unwrap();
    h.record(back.clone(), EditKind::Paste);
    assert_eq!(h.redo("x".into()), None);
}

/// The box's pasted image is a pill in its text: taking it off is a deletion, undone whole.
#[test]
fn removing_an_image_pill_undoes() {
    let mut h = UndoHistory::default();
    let before = "fix it [Image #1]".to_string();
    h.record(before.clone(), EditKind::Delete);
    assert_eq!(h.undo("fix it ".into()), Some(before));
}

#[test]
fn recall_undoes_to_the_draft() {
    let mut h = UndoHistory::default();
    let mut text = String::new();
    type_in(&mut h, &mut text, "draft");
    h.record(text.clone(), EditKind::Recall);
    let recalled = "an older prompt".to_string();
    assert_eq!(h.undo(recalled).as_deref(), Some("draft"));
}

/// A run of ⌫ comes back with one ⌘Z, as macOS fields do (the review's finding 14).
#[test]
fn a_run_of_deletes_undoes_as_one_step() {
    let mut h = UndoHistory::default();
    let mut text = String::new();
    type_in(&mut h, &mut text, "hello");
    h.break_run();
    for _ in 0..3 {
        h.record(text.clone(), EditKind::Delete);
        text.pop();
    }
    assert_eq!(text, "he");
    assert_eq!(h.undo(text.clone()).as_deref(), Some("hello"));
    // Typing after deleting starts a new step.
    let mut h = UndoHistory::default();
    let mut text = "ab".to_string();
    h.record(text.clone(), EditKind::Delete);
    text.pop();
    type_in(&mut h, &mut text, "x");
    assert_eq!(h.undo(text.clone()).as_deref(), Some("a"));
}

#[test]
fn a_caret_move_breaks_the_word() {
    let mut h = UndoHistory::default();
    let mut text = String::new();
    type_in(&mut h, &mut text, "ab");
    h.break_run();
    type_in(&mut h, &mut text, "cd");
    assert_eq!(h.undo(text.clone()).as_deref(), Some("ab"));
}

#[test]
fn send_clears_history() {
    let mut h = UndoHistory::default();
    let mut text = String::new();
    type_in(&mut h, &mut text, "sent");
    h.clear();
    assert_eq!(h.undo(String::new()), None);
}
