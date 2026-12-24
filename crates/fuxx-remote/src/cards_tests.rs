//! Decisions as cards: permissions, the agent's questions, finished plans; first answer wins.

use super::*;
use crate::fixture::{Sees, TAB, card_of, flying, posts, tap, typed, view};
use crate::{Button, CardId, OpenAsk, Out, Part, PhoneAnswer, Settled, TabView, ToTab};

fn asking(ask: OpenAsk) -> TabView {
    let mut v = view();
    v.ask = Some(ask);
    v
}

fn permission() -> OpenAsk {
    OpenAsk::Permission {
        id: "p1".into(),
        what: "rm -rf target".into(),
        detail: None,
    }
}

#[test]
fn a_permission_shows_its_command_as_written() {
    let mut r = flying();
    let out = r.observe(
        TAB,
        &asking(OpenAsk::Permission {
            id: "p9".into(),
            what: "rm *.tmp".into(),
            detail: Some("**all** of my_dir".into()),
        }),
    );
    assert_eq!(posts(&out), ["Permission: rm *.tmp\n\n**all** of my_dir"]);
}

#[test]
fn a_multi_line_permission_keeps_its_indentation() {
    let mut r = flying();
    let what = "python3 - <<'EOF'\nfor f in files:\n    print(f)\nEOF";
    let detail = "{\n  \"path\": \"a_b\"\n}";
    let out = r.observe(
        TAB,
        &asking(OpenAsk::Permission {
            id: "p8".into(),
            what: what.into(),
            detail: Some(detail.into()),
        }),
    );
    assert_eq!(posts(&out), [format!("Permission:\n\n{what}\n\n{detail}")]);
}

fn settled(id: &str, word: &str) -> TabView {
    let mut v = view();
    v.settled = vec![Settled {
        id: id.into(),
        word: word.into(),
    }];
    v
}

fn buttons_of(out: &[Out]) -> Vec<Vec<Button>> {
    out.iter()
        .find_map(|o| match o {
            Out::Post { buttons, .. } | Out::EditCard { buttons, .. } if !buttons.is_empty() => {
                Some(buttons.clone())
            }
            _ => None,
        })
        .unwrap_or_default()
}

fn edit_text(out: &[Out]) -> String {
    out.iter()
        .find_map(|o| match o {
            Out::EditCard { text, .. } => Some(crate::telegram::html::plain_text(text, usize::MAX)),
            _ => None,
        })
        .expect("an edit")
}

fn labels(rows: &[Vec<Button>]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|b| match b {
                    Button::Tap { label, .. } | Button::Thread { label, .. } => label.clone(),
                })
                .collect()
        })
        .collect()
}

#[test]
fn a_permission_becomes_allow_deny() {
    let mut r = flying();
    let out = r.observe(TAB, &asking(permission()));
    assert!(posts(&out)[0].contains("rm -rf target"));
    assert_eq!(labels(&buttons_of(&out)), vec![vec!["Allow", "Deny"]]);
}

#[test]
fn the_same_ask_is_carded_once() {
    let mut r = flying();
    r.observe(TAB, &asking(permission()));
    assert!(r.observe(TAB, &asking(permission())).is_empty());
}

#[test]
fn tapping_allow_answers_and_settles_the_card() {
    let mut r = flying();
    let card = card_of(&r.observe(TAB, &asking(permission())));
    let step = tap(&mut r, card, 0);
    assert_eq!(
        step.to_tab,
        vec![ToTab::Answer {
            tab: TAB,
            id: "p1".into(),
            answer: PhoneAnswer::Allow
        }]
    );
    assert!(edit_text(&step.out).ends_with("Allowed from the phone"));
    assert!(buttons_of(&step.out).is_empty());
}

#[test]
fn a_tap_on_a_settled_card_only_says_how() {
    let mut r = flying();
    let card = card_of(&r.observe(TAB, &asking(permission())));
    tap(&mut r, card, 1);
    let again = tap(&mut r, card, 0);
    assert!(again.to_tab.is_empty());
    assert_eq!(
        again.out,
        vec![Out::Ack {
            tap: "t".into(),
            text: Some("Already answered: Denied".into())
        }]
    );
}

#[test]
fn a_card_from_an_earlier_run_is_refused() {
    let mut r = flying();
    let step = tap(&mut r, CardId(99), 0);
    assert!(step.to_tab.is_empty());
    assert!(matches!(&step.out[..], [Out::Ack { text: Some(t), .. }] if t.contains("earlier run")));
}

#[test]
fn an_ask_answered_at_the_mac_edits_its_card() {
    let mut r = flying();
    let card = card_of(&r.observe(TAB, &asking(permission())));
    let out = r.observe(TAB, &settled("p1", "Denied"));
    assert!(
        matches!(&out[..], [Out::EditCard { card: c, buttons, .. }] if *c == card && buttons.is_empty())
    );
    assert!(edit_text(&out).ends_with("Answered at the Mac: Denied"));
    // And a tap after it only says how.
    assert_eq!(
        tap(&mut r, card, 0).out,
        vec![Out::Ack {
            tap: "t".into(),
            text: Some("Already answered: Denied".into())
        }]
    );
}

#[test]
fn an_ask_answered_by_your_message_says_so() {
    let mut r = flying();
    r.observe(TAB, &asking(permission()));
    let step = typed(
        &mut r,
        "no, run cargo clean instead",
        &Sees(asking(permission())),
    );
    assert_eq!(
        step.to_tab,
        vec![ToTab::Send {
            tab: TAB,
            text: "no, run cargo clean instead".into()
        }]
    );
    assert!(
        edit_text(&r.observe(TAB, &settled("p1", "Denied")))
            .ends_with("Answered by your message: Denied")
    );
}

fn question(parts: Vec<Part>) -> OpenAsk {
    OpenAsk::Question {
        id: "q1".into(),
        parts,
    }
}

fn part(text: &str, options: &[&str], multi: bool) -> Part {
    Part {
        text: text.into(),
        options: options.iter().map(|o| o.to_string()).collect(),
        multi,
    }
}

#[test]
fn a_question_part_with_options_becomes_buttons() {
    let mut r = flying();
    let out = r.observe(
        TAB,
        &asking(question(vec![
            part("Which db?", &["Postgres", "SQLite"], false),
            part("Name?", &[], false),
        ])),
    );
    assert_eq!(posts(&out).len(), 2);
    assert_eq!(
        labels(&buttons_of(&out)),
        vec![vec!["Postgres"], vec!["SQLite"]]
    );
    assert!(posts(&out)[1].contains("Reply with your answer"));
}

#[test]
fn a_single_part_tap_answers_the_question() {
    let mut r = flying();
    let card = card_of(&r.observe(
        TAB,
        &asking(question(vec![part(
            "Which db?",
            &["Postgres", "SQLite"],
            false,
        )])),
    ));
    let step = tap(&mut r, card, 1);
    assert_eq!(
        step.to_tab,
        vec![ToTab::AnswerQuestion {
            tab: TAB,
            id: "q1".into(),
            answers: vec![(vec!["SQLite".into()], None)]
        }]
    );
}

#[test]
fn a_multi_part_toggles_and_sends_on_done() {
    let mut r = flying();
    let card = card_of(&r.observe(
        TAB,
        &asking(question(vec![part(
            "Which checks?",
            &["fmt", "clippy", "tests"],
            true,
        )])),
    ));
    let first = tap(&mut r, card, 0);
    assert!(first.to_tab.is_empty());
    assert_eq!(labels(&buttons_of(&first.out))[0], vec!["☑ fmt"]);
    tap(&mut r, card, 2);
    let done = tap(&mut r, card, DONE);
    assert_eq!(
        done.to_tab,
        vec![ToTab::AnswerQuestion {
            tab: TAB,
            id: "q1".into(),
            answers: vec![(vec!["fmt".into(), "tests".into()], None)]
        }]
    );
}

#[test]
fn typed_text_answers_the_first_open_part() {
    let mut r = flying();
    let ask = asking(question(vec![
        part("Name?", &[], false),
        part("Which db?", &["Postgres", "SQLite"], false),
    ]));
    let out = r.observe(TAB, &ask);
    let db_card = match &out[1] {
        Out::Post {
            card: Some(card), ..
        } => *card,
        other => panic!("{other:?}"),
    };
    assert!(
        typed(&mut r, "billing", &Sees(ask.clone()))
            .to_tab
            .is_empty()
    );
    assert_eq!(
        tap(&mut r, db_card, 0).to_tab,
        vec![ToTab::AnswerQuestion {
            tab: TAB,
            id: "q1".into(),
            answers: vec![
                (Vec::new(), Some("billing".into())),
                (vec!["Postgres".into()], None)
            ]
        }]
    );
}

fn plan() -> OpenAsk {
    OpenAsk::Plan {
        id: "pl1".into(),
        title: "Split the parser".into(),
        markdown: "# Plan\n1. split".into(),
    }
}

#[test]
fn a_finished_plan_goes_as_a_file_with_approve_and_keep_planning() {
    let mut r = flying();
    let out = r.observe(TAB, &asking(plan()));
    match &out[..] {
        [
            Out::Post {
                file: Some((name, body)),
                text,
                ..
            },
        ] => {
            assert_eq!(name, "plan.md");
            assert_eq!(body, "# Plan\n1. split");
            assert!(text.contains("Split the parser"));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        labels(&buttons_of(&out)),
        vec![vec!["Approve", "Keep planning"]]
    );
}

#[test]
fn approve_answers_the_plan() {
    let mut r = flying();
    let card = card_of(&r.observe(TAB, &asking(plan())));
    assert_eq!(
        tap(&mut r, card, 0).to_tab,
        vec![ToTab::Answer {
            tab: TAB,
            id: "pl1".into(),
            answer: PhoneAnswer::Approve
        }]
    );
}

#[test]
fn keep_planning_takes_the_next_message_as_the_note() {
    let mut r = flying();
    let card = card_of(&r.observe(TAB, &asking(plan())));
    let step = tap(&mut r, card, 1);
    assert!(step.to_tab.is_empty());
    assert_eq!(posts(&step.out), vec!["Send your note."]);
    assert_eq!(
        typed(&mut r, "split task 3 in two", &Sees(asking(plan()))).to_tab,
        vec![ToTab::Answer {
            tab: TAB,
            id: "pl1".into(),
            answer: PhoneAnswer::KeepPlanning("split task 3 in two".into())
        }]
    );
}

#[test]
fn typed_text_while_a_plan_waits_is_the_note() {
    let mut r = flying();
    r.observe(TAB, &asking(plan()));
    assert_eq!(
        typed(&mut r, "fewer tasks", &Sees(asking(plan()))).to_tab,
        vec![ToTab::Answer {
            tab: TAB,
            id: "pl1".into(),
            answer: PhoneAnswer::KeepPlanning("fewer tasks".into())
        }]
    );
}

#[test]
fn a_tap_from_an_earlier_run_never_answers_a_live_card() {
    // Yesterday's card 1 (run 0) against today's live permission, card 1 of run 1.
    let mut r = flying();
    let live = card_of(&r.observe(TAB, &asking(permission())));
    assert_eq!(live.0 & 0xffff, 1);
    let yesterday = CardId(live.0 & 0xffff);
    let step = tap(&mut r, yesterday, 0);
    assert!(step.to_tab.is_empty(), "{step:?}");
    assert!(matches!(&step.out[..], [Out::Ack { text: Some(t), .. }] if t.contains("earlier run")));
}

#[test]
fn a_tap_from_another_topic_is_refused() {
    let mut r = flying();
    let card = card_of(&r.observe(TAB, &asking(permission())));
    let mut msg = crate::Incoming {
        chat: crate::fixture::CHAT,
        user: crate::fixture::YOU,
        thread: Some(crate::ThreadId(99)),
        date: crate::fixture::NOW,
        threads_on: true,
        kind: crate::Kind::Tap {
            tap: "t".into(),
            card,
            choice: 0,
        },
    };
    let step = r.incoming(msg.clone(), crate::fixture::NOW, false, &Sees(view()));
    assert!(step.to_tab.is_empty(), "{step:?}");
    msg.thread = Some(crate::fixture::TOPIC);
    assert_eq!(
        r.incoming(msg, crate::fixture::NOW, false, &Sees(view()))
            .to_tab
            .len(),
        1
    );
}
