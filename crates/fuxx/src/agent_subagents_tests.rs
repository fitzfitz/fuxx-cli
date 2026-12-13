use super::*;
use fuxx_agent::providers::LaneControls;

fn lane(id: &str, status: LaneStatus) -> Lane {
    Lane {
        id: id.into(),
        parent: None,
        label: id.into(),
        kind: "Explore".into(),
        task: String::new(),
        model: None,
        status,
        tokens: None,
        tools: None,
        last_tool: None,
        controls: LaneControls::default(),
        runs: 1,
    }
}

/// Chore 31: one running mark at a time. The chat's (Main's status line, or a live
/// subagent's own view) is it while it shows; the tab spins only without it, and only while
/// one runs; the relay chip's mark stays still beside it.
#[test]
fn only_the_chat_mark_spins() {
    assert!(chat_mark_shown(true, None), "Main's status line");
    assert!(!chat_mark_shown(false, None));
    assert!(chat_mark_shown(false, Some(true)), "a live subagent's view");
    assert!(!chat_mark_shown(false, Some(false)), "a finished one's");
    let running = [lane("a", LaneStatus::Working)];
    assert!(!tab_spins(&running, true));
    assert!(tab_spins(&running, false));
    assert!(!tab_spins(&[lane("a", LaneStatus::Done)], false));
    assert!(
        !tab_spins(&[lane("a", LaneStatus::Waiting)], false),
        "waits: red, still"
    );
}

/// The review of chores 24–31: in a subagent's view the folder tab's mark is the only sign
/// that Main (or another subagent) waits on you, so it hides there only while work runs;
/// in Main the status line carries the question (chore 17).
#[test]
fn the_folder_mark_keeps_a_wait_in_a_subagent_view() {
    assert!(
        folder_mark_hidden(true, None, true),
        "Main: the line says it"
    );
    assert!(
        folder_mark_hidden(false, Some(true), false),
        "a live view, working"
    );
    assert!(
        !folder_mark_hidden(false, Some(true), true),
        "a live view, one waits"
    );
    assert!(
        !folder_mark_hidden(false, Some(false), false),
        "a finished one's view"
    );
    assert!(!folder_mark_hidden(false, None, false));
}

fn six() -> Vec<Lane> {
    vec![
        lane("a", LaneStatus::Done),
        lane("b", LaneStatus::Working),
        lane("c", LaneStatus::Failed("boom".into())),
        lane("d", LaneStatus::Waiting),
        lane("e", LaneStatus::Stopped),
        lane("f", LaneStatus::Working),
    ]
}

#[test]
fn the_tab_counts_finished_of_all() {
    assert_eq!(tab_words(&six()), "3/6");
    let done = vec![lane("a", LaneStatus::Done), lane("b", LaneStatus::Ended)];
    // Chore 34: all finished, no words (the tab shrinks to its green icon).
    assert_eq!(tab_words(&done), "");
}

#[test]
fn needing_you_beats_running_beats_done() {
    assert_eq!(tab_tone(&six()), TabTone::NeedsYou);
    let running = vec![lane("a", LaneStatus::Done), lane("b", LaneStatus::Working)];
    assert_eq!(tab_tone(&running), TabTone::Running);
    let done = vec![
        lane("a", LaneStatus::Done),
        lane("b", LaneStatus::Failed(String::new())),
    ];
    assert_eq!(tab_tone(&done), TabTone::Done);
}

#[test]
fn the_header_says_done_running_and_needs_you() {
    assert_eq!(
        header(&six()),
        "3 of 6 done \u{b7} 2 running \u{b7} 1 needs you"
    );
    let done = vec![lane("a", LaneStatus::Done)];
    assert_eq!(header(&done), "1 of 1 done");
}

#[test]
fn rows_put_you_first_then_running_then_finished_newest_first() {
    // d waits; f and b run (f newer); e, c, a finished (newest first).
    assert_eq!(order(&six()), [3, 5, 1, 4, 2, 0]);
}

#[test]
fn a_waiting_row_says_needs_you() {
    assert_eq!(
        row_words("Needs input \u{b7} 1m 2s", &LaneStatus::Waiting),
        "Needs you \u{b7} 1m 2s"
    );
    assert_eq!(
        row_words("Running Read \u{b7} 12s", &LaneStatus::Working),
        "Running Read \u{b7} 12s"
    );
}
