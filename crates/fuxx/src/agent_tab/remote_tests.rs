//! What the phone reads from a tab's conversation (its turn's end, the ask waiting, the asks settled, the task list)
//! and how a phone answer becomes the box's own.

use super::*;
use fuxx_agent::agent_conversation::{Answer, Conversation};
use fuxx_agent::providers::{Event, PlanDraft, QOption, Question, TodoItem, TodoState};
use fuxx_remote::{OpenAsk, Part, PhoneAnswer, Settled, Tick};

fn turn() -> Conversation {
    let mut c = Conversation::new();
    c.you("go".into(), vec![]);
    c
}

fn said(c: &mut Conversation, id: &str, text: &str) {
    c.apply(Event::MessageDone {
        message: id.into(),
        text: text.into(),
        parent: None,
    });
}

fn permission(c: &mut Conversation, id: &str, plan: Option<PlanDraft>) {
    c.apply(Event::Permission {
        id: id.into(),
        tool: "Bash".into(),
        what: "rm -rf target".into(),
        detail: String::new(),
        always: Some("Always allow".into()),
        about: None,
        by: None,
        plan,
    });
}

#[test]
fn turn_end_is_the_last_marked_reply() {
    let mut c = turn();
    said(&mut c, "m1", "Looking around.");
    said(&mut c, "m2", "All green.");
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    let end = turn_end_of(&c);
    assert_eq!((end.text.as_deref(), end.error), (Some("All green."), None));
    // Its place: the same end read again is the same, so it is posted once.
    assert!(end.at.is_some());
    assert_eq!(turn_end_of(&c).at, end.at);
}

#[test]
fn an_error_the_turn_recovered_from_is_not_reported() {
    let mut c = turn();
    c.apply(Event::Error("hiccup".into()));
    said(&mut c, "m1", "All green.");
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    assert_eq!(turn_end_of(&c).error, None);
}

#[test]
fn a_turn_with_no_words_of_its_own_has_no_text() {
    let mut c = turn();
    said(&mut c, "m1", "Earlier.");
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    c.you("again".into(), vec![]);
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    let end = turn_end_of(&c);
    assert_eq!((end.text, end.error), (None, None));
}

#[test]
fn turn_end_after_an_error() {
    let mut c = turn();
    c.apply(Event::TurnDone {
        ok: false,
        message: Some("exit code 1".into()),
    });
    assert_eq!(turn_end_of(&c).error.as_deref(), Some("exit code 1"));
}

#[test]
fn remote_view_reads_todos_without_a_render() {
    let mut c = turn();
    c.apply(Event::Todo(vec![
        TodoItem {
            text: "Read".into(),
            state: TodoState::Done,
        },
        TodoItem {
            text: "Split".into(),
            state: TodoState::Active,
        },
        TodoItem {
            text: "Test".into(),
            state: TodoState::Pending,
        },
    ]));
    assert_eq!(
        todos_of(&c),
        vec![
            ("Read".into(), Tick::Done),
            ("Split".into(), Tick::Active),
            ("Test".into(), Tick::Pending)
        ]
    );
}

#[test]
fn the_open_ask_is_read() {
    let mut c = turn();
    permission(&mut c, "p1", None);
    assert_eq!(
        open_ask_of(&c),
        Some(OpenAsk::Permission {
            id: "p1".into(),
            what: "rm -rf target".into(),
            detail: None
        })
    );
    let mut c = turn();
    let draft = PlanDraft {
        title: "Split the parser".into(),
        markdown: "# Plan".into(),
        file: None,
    };
    permission(&mut c, "pl1", Some(draft));
    assert_eq!(
        open_ask_of(&c),
        Some(OpenAsk::Plan {
            id: "pl1".into(),
            title: "Split the parser".into(),
            markdown: "# Plan".into()
        })
    );
    let mut c = turn();
    let option = |label: &str| QOption {
        label: label.into(),
        description: String::new(),
        preview: None,
    };
    c.apply(Event::Question {
        id: "q1".into(),
        questions: vec![Question {
            header: "Database".into(),
            text: "Which one?".into(),
            options: vec![option("Postgres"), option("SQLite")],
            multi: false,
        }],
        by: None,
    });
    assert_eq!(
        open_ask_of(&c),
        Some(OpenAsk::Question {
            id: "q1".into(),
            parts: vec![Part {
                text: "Database: Which one?".into(),
                options: vec!["Postgres".into(), "SQLite".into()],
                multi: false
            }]
        })
    );
}

#[test]
fn answer_from_phone_checks_the_ask_id() {
    let mut c = turn();
    permission(&mut c, "p1", None);
    assert!(ask_is(&c, "p1"));
    assert!(!ask_is(&c, "p0"));
    c.answered("p1", Answer::Allowed);
    assert!(!ask_is(&c, "p1"));
}

#[test]
fn keep_planning_from_phone_sends_the_note() {
    assert_eq!(
        phone_answer(PhoneAnswer::KeepPlanning("fewer tasks".into())),
        Answer::Denied(Some("fewer tasks".into()))
    );
    assert_eq!(phone_answer(PhoneAnswer::Approve), Answer::Allowed);
    assert_eq!(phone_answer(PhoneAnswer::Allow), Answer::Allowed);
    assert_eq!(phone_answer(PhoneAnswer::Deny), Answer::Denied(None));
}

#[test]
fn settled_asks_say_how() {
    let mut c = turn();
    permission(&mut c, "p1", None);
    c.answered("p1", Answer::Denied(Some("no".into())));
    let draft = PlanDraft {
        title: "Plan".into(),
        markdown: "# Plan".into(),
        file: None,
    };
    permission(&mut c, "pl1", Some(draft));
    c.answered("pl1", Answer::Allowed);
    assert_eq!(
        settled_of(&c),
        vec![
            Settled {
                id: "p1".into(),
                word: "Denied".into()
            },
            Settled {
                id: "pl1".into(),
                word: "Approved".into()
            }
        ]
    );
}

#[test]
fn a_held_model_switch_says_so() {
    assert_eq!(
        chose_line("Model", "Opus", true),
        "Model: Opus — from your next message"
    );
    assert_eq!(chose_line("Mode", "Plan", false), "Mode: Plan");
}

#[test]
fn phone_run_line_says_what_happens() {
    use fuxx_remote::PhoneRun;
    assert_eq!(
        phone_run_line(PhoneRun::Clear, true, false),
        "Starting a fresh conversation."
    );
    assert_eq!(
        phone_run_line(PhoneRun::Compact, true, false),
        "Compacting the conversation."
    );
    assert_eq!(
        phone_run_line(PhoneRun::Clear, false, false),
        "/clear isn't available in this tab right now."
    );
    assert_eq!(
        phone_run_line(PhoneRun::Compact, false, false),
        "/compact isn't available in this tab right now."
    );
}

#[test]
fn phone_compact_in_the_classic_view_says_so_not_compacting() {
    use fuxx_remote::PhoneRun;
    assert_eq!(
        phone_run_line(PhoneRun::Compact, true, true),
        crate::agent_tab::shared::COMPACT_IN_CLASSIC
    );
}
