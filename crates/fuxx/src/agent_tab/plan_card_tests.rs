use super::*;
use crate::agent_markdown::parse;

/// Chore 38: Show plan opens the plan's file only when it is one on disk; no file, or one
/// gone since, gives no link.
#[test]
fn show_plan_needs_the_file_on_disk() {
    let dir = fuxx_base::test_temp::dir("plan-show-target");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("retry-current-endpoint.md");
    std::fs::write(&file, "# Plan\n").unwrap();
    assert_eq!(plan_show_target(Some(&file)), Some(file.clone()));
    assert_eq!(plan_show_target(Some(&dir.join("gone.md"))), None);
    assert_eq!(plan_show_target(Some(&dir)), None, "a folder isn't a plan");
    assert_eq!(plan_show_target(None), None);
}

/// The review's Important 1 and 2: a note is being written only while a plan waits (a
/// Keep planning… left over from an expired plan counts for nothing), and typing counts.
#[test]
fn noting_needs_a_waiting_plan() {
    assert!(plan_noting_now(true, true, false), "Keep planning pressed");
    assert!(plan_noting_now(true, false, true), "typing");
    assert!(!plan_noting_now(true, false, false));
    assert!(
        !plan_noting_now(false, true, true),
        "no plan waits: a stale note is nothing"
    );
}

/// The review's Important 3: only the oldest waiting ask's card answers (its buttons send to
/// that request); a later plan waits its turn.
#[test]
fn only_the_oldest_waiting_plan_is_live() {
    assert!(plan_live(Some(4), 4));
    assert!(!plan_live(Some(2), 4));
    assert!(!plan_live(None, 4));
}

/// The review's Important 5: the footer counts as in view only when it was painted in the
/// frame just drawn, inside the chat's view.
#[test]
fn a_footer_not_painted_last_frame_is_out_of_view() {
    use gpui::{Bounds, point, px, size};
    let view = Bounds::new(point(px(0.), px(0.)), size(px(500.), px(400.)));
    let inside = Bounds::new(point(px(0.), px(300.)), size(px(500.), px(40.)));
    let below = Bounds::new(point(px(0.), px(390.)), size(px(500.), px(40.)));
    assert!(!footer_out(Some((inside, 7)), 7, view));
    assert!(
        footer_out(Some((inside, 6)), 7, view),
        "painted an older frame"
    );
    assert!(footer_out(Some((below, 7)), 7, view));
    assert!(footer_out(None, 7, view));
}

#[test]
fn submit_on_a_plan() {
    assert_eq!(plan_submit("", false), Some(Answer::AlwaysAllowed));
    assert_eq!(plan_submit("  ", false), Some(Answer::AlwaysAllowed));
    assert_eq!(
        plan_submit("", true),
        None,
        "writing a note: Enter can't approve"
    );
    assert_eq!(
        plan_submit(" split step 2 ", false),
        Some(Answer::Denied(Some("split step 2".into())))
    );
}

#[test]
fn the_outline_lists_level_two_headings() {
    let md = "# Retry\n\n## Context\nx\n\n## Steps\n1. a\n\n### Detail\n\n## Verification\n- t";
    assert_eq!(
        plan_outline(&parse(md)),
        ["Context", "Steps", "Verification"]
    );
}

#[test]
fn steps_are_the_top_numbered_items() {
    let md = "# P\n\n1. a\n2. b\n   1. nested\n3. c\n\n- bullet";
    assert_eq!(plan_steps(&parse(md)), 3);
}

#[test]
fn a_long_plan_folds() {
    let short = "# P\n\n1. a\n2. b";
    let long: String = (0..13).map(|i| format!("line {i}\n\n")).collect();
    assert!(!plan_is_long(short));
    assert!(plan_is_long(&long));
}

#[test]
fn span_words_join() {
    assert_eq!(
        words(&[Span::Text("a ".into()), Span::Code("b".into())]),
        "a b"
    );
}
