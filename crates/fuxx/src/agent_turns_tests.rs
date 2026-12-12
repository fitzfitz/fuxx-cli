use super::Kind::{Agent, Ask, Other, Tool, You};
use super::*;

#[test]
fn a_done_turn_keeps_its_last_message() {
    let kinds = [You, Agent, Tool, Tool, Agent, Tool, Agent];
    assert_eq!(
        turns(&kinds),
        [Turn {
            head: 1,
            tail: 6,
            end: 7,
            steps: 2,
            kept: None,
        }]
    );
}

#[test]
fn a_working_turn_keeps_its_current_step() {
    // The latest message and the calls after it stay; the steps before fold.
    let kinds = [You, Agent, Tool, Agent, Tool, Tool];
    let t = &turns(&kinds)[0];
    assert_eq!((t.head, t.tail, t.end, t.steps), (1, 3, 6, 2));
    assert_eq!(t.folds(), 1..3);
}

#[test]
fn nothing_to_hide_is_no_fold() {
    assert!(turns(&[You, Agent]).is_empty(), "a plain answer");
    assert!(turns(&[You, Agent, Tool]).is_empty(), "the first step only");
    assert!(turns(&[You, Tool, Tool]).is_empty(), "no message yet");
    assert!(turns(&[You]).is_empty());
}

#[test]
fn a_waiting_card_is_never_folded() {
    let kinds = [You, Agent, Tool, Ask, Agent, Tool, Agent];
    let t = &turns(&kinds)[0];
    assert_eq!(t.tail, 3, "the card and everything after it stay shown");
    // Waiting right after the first step: nothing before it to fold but that step.
    assert!(turns(&[You, Ask, Agent, Tool, Agent]).is_empty());
}

#[test]
fn an_answered_plan_stays_and_the_work_after_it_folds_on_its_own() {
    use super::Kind::Plan;
    let kinds = [
        You, Agent, Tool, Agent, Plan, Agent, Tool, Agent, Tool, Agent,
    ];
    let got: Vec<(usize, usize, usize)> = turns(&kinds)
        .iter()
        .map(|t| (t.head, t.tail, t.end))
        .collect();
    assert_eq!(
        got,
        [(1, 3, 4), (5, 9, 10)],
        "the plan's row (4) in neither"
    );
}

#[test]
fn each_turn_folds_on_its_own() {
    let kinds = [
        Other, Agent, Tool, // before your first message: no turn
        You, Agent, Tool, Agent, // turn 1
        You, Agent, // a plain answer
        You, Agent, Tool, Other, Tool, Agent, // turn 3: two steps
    ];
    let got: Vec<(usize, usize, usize, usize)> = turns(&kinds)
        .iter()
        .map(|t| (t.head, t.tail, t.end, t.steps))
        .collect();
    assert_eq!(got, [(4, 6, 7, 1), (10, 14, 15, 2)]);
    let all = turns(&kinds);
    assert_eq!(turn_at(&all, 5).map(|t| t.head), Some(4));
    assert_eq!(turn_at(&all, 6), None, "the kept message");
    assert_eq!(turn_at(&all, 3), None, "your message");
    assert_eq!(turn_at(&all, 8), None, "a turn that doesn't fold");
}

#[test]
fn turn_ends_pairs_each_message_with_its_last_row() {
    use super::Kind::Plan;
    assert_eq!(
        turn_ends(&[You, Agent, Tool, Agent, You, Agent, Other]),
        [(0, 3), (4, 6)]
    );
    assert!(turn_ends(&[You]).is_empty(), "nothing after it yet");
    assert_eq!(
        turn_ends(&[You, Tool, Plan, Tool, Agent]),
        [(0, 4)],
        "an answered plan doesn't end the turn"
    );
    assert_eq!(turn_ends(&[Other, You, Agent]), [(1, 2)]);
}

#[test]
fn the_line_says_how_long_and_how_many_steps() {
    let m = |s| Some(Duration::from_secs(s));
    assert_eq!(words(9, m(341), false), "Worked for 5m 41s · 9 steps");
    assert_eq!(words(4, m(125), true), "Working for 2m 5s · 4 steps");
    assert_eq!(words(1, None, false), "Worked · 1 step");
}

/// Your reports, 2026-12-11 (an answer folded away when a background task's report came in after
/// it) and 2026-12-12 (each pause for background work its own "Worked · 1 step", its words shown),
/// then your pick ("one fold, first + last shown"): everything from your message to your next is
/// one turn; its first answer and its last words stay shown, a pause's words fold.
#[test]
fn pauses_fold_into_your_turn_with_its_first_answer_kept() {
    use super::Kind::Answer;
    let kinds = [
        You, Tool, Tool, Answer, // your turn's answer: kept shown
        Tool, Answer, // a pause ("still running, I'll go on"): folds
        Tool, Tool, Answer, // the last words: shown
    ];
    let all = turns(&kinds);
    let got: Vec<_> = all
        .iter()
        .map(|t| (t.head, t.tail, t.end, t.steps, t.kept))
        .collect();
    assert_eq!(got, [(1, 8, 9, 3, Some(3))]);
    let t = &all[0];
    assert!(!t.hides(3), "your turn's first answer stays shown");
    assert!(t.hides(5), "a pause's words fold");
    assert!(t.hides(2) && t.hides(4) && t.hides(7), "the steps fold");
    assert!(!t.hides(8), "the last words stay shown");
    assert_eq!(
        turn_at(&all, 3).map(|t| t.head),
        Some(1),
        "still in the turn"
    );
}

#[test]
fn an_answer_straight_after_your_message_stays_above_the_fold() {
    use super::Kind::Answer;
    // No step before it, so nothing of your turn folds: what the agent did by itself after it
    // folds on its own, its last words shown, the pause's words folded.
    let kinds = [You, Answer, Tool, Answer, Tool, Answer];
    let got: Vec<_> = turns(&kinds)
        .iter()
        .map(|t| (t.head, t.tail, t.end, t.kept))
        .collect();
    assert_eq!(got, [(2, 5, 6, None)]);
}

#[test]
fn an_answer_before_your_message_or_at_the_end_starts_nothing() {
    use super::Kind::Answer;
    // The usual turn: its answer is its last row, and your next message starts the next.
    let kinds = [
        You, Tool, Agent, Tool, Answer, You, Tool, Agent, Tool, Answer,
    ];
    let got: Vec<(usize, usize, usize)> = turns(&kinds)
        .iter()
        .map(|t| (t.head, t.tail, t.end))
        .collect();
    assert_eq!(got, [(1, 4, 5), (6, 9, 10)]);
    // An answered plan right after an answer: the plan starts the turn, as before.
    use super::Kind::Plan;
    let kinds = [You, Tool, Answer, Plan, Tool, Tool, Agent];
    let got: Vec<(usize, usize)> = turns(&kinds).iter().map(|t| (t.head, t.end)).collect();
    assert_eq!(got, [(1, 3), (4, 7)]);
}
