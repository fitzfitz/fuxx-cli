//! What `/status`, `/tasks`, `/subagents`, `/model` and `/mode` answer.

use crate::fixture::{Sees, TAB, card_of, flying, posts, tap, typed, view};
use crate::{Choice, OpenAsk, Pick, TabView, Tick, ToTab};
use fuxx_wire::status::Status;

fn reply(words: &str, v: TabView) -> String {
    let mut r = flying();
    posts(&typed(&mut r, words, &Sees(v)).out).join("\n")
}

#[test]
fn own_words_shown_as_written() {
    let mut v = view();
    v.todos = vec![
        ("fix *.rs".into(), Tick::Active),
        ("my_file_name".into(), Tick::Pending),
        ("1. step".into(), Tick::Pending),
        ("**bold** `code`".into(), Tick::Pending),
    ];
    assert_eq!(
        reply("/tasks", v),
        "▸ fix *.rs\n○ my_file_name\n○ 1. step\n○ **bold** `code`"
    );
}

#[test]
fn status_reply() {
    let mut v = view();
    v.for_secs = 134;
    v.step = Some("Running cargo test".into());
    v.todos = vec![
        ("a".into(), Tick::Done),
        ("b".into(), Tick::Done),
        ("c".into(), Tick::Active),
        ("d".into(), Tick::Pending),
        ("e".into(), Tick::Pending),
        ("f".into(), Tick::Pending),
    ];
    assert_eq!(
        reply("/status", v),
        "Working · 2:14 · Task 3/6 · Running cargo test"
    );
}

#[test]
fn status_reply_when_waiting_or_done() {
    let mut v = view();
    v.status = Status::Waiting;
    v.for_secs = 3_725;
    v.ask = Some(OpenAsk::Permission {
        id: "p".into(),
        what: "rm -rf target".into(),
        detail: None,
    });
    assert_eq!(
        reply("/status", v),
        "Waiting for you · 1:02:05 · Permission: rm -rf target"
    );
    let mut done = view();
    done.status = Status::Done;
    done.for_secs = 5;
    assert_eq!(reply("/status", done), "Done · 0:05");
}

#[test]
fn tasks_reply() {
    let mut v = view();
    v.todos = vec![
        ("Read the parser".into(), Tick::Done),
        ("Split it".into(), Tick::Active),
        ("Run the tests".into(), Tick::Pending),
    ];
    insta::assert_snapshot!(reply("/tasks", v), @r"
    ✓ Read the parser
    ▸ Split it
    ○ Run the tests
    ");
    assert_eq!(reply("/tasks", view()), "No task list yet.");
}

#[test]
fn subagents_reply() {
    let mut v = view();
    v.lanes_header = Some("1 of 2 done · 1 running".into());
    v.lanes = vec!["● Explore — reading crates/".into(), "✓ Plan — done".into()];
    insta::assert_snapshot!(reply("/subagents", v), @r"
    1 of 2 done · 1 running
    ● Explore — reading crates/
    ✓ Plan — done
    ");
    assert_eq!(reply("/subagents", view()), "No subagents.");
}

fn models() -> TabView {
    let mut v = view();
    v.models = ["opus", "sonnet", "haiku"]
        .map(|id| Choice {
            id: id.into(),
            label: format!("{}{}", id[..1].to_uppercase(), &id[1..]),
        })
        .to_vec();
    v.model_now = Some("sonnet".into());
    v.modes = [
        ("default", "Default"),
        ("plan", "Plan"),
        ("acceptEdits", "Accept edits"),
    ]
    .map(|(id, label)| Choice {
        id: id.into(),
        label: label.into(),
    })
    .to_vec();
    v.mode_now = Some("default".into());
    v
}

#[test]
fn model_alone_lists_buttons() {
    let mut r = flying();
    let step = typed(&mut r, "/model", &Sees(models()));
    assert_eq!(posts(&step.out), vec!["Model: Sonnet. Pick one:"]);
    let card = card_of(&step.out);
    assert_eq!(
        tap(&mut r, card, 0).to_tab,
        vec![ToTab::Choose {
            tab: TAB,
            pick: Pick::Model("opus".into())
        }]
    );
}

#[test]
fn model_with_an_arg_picks_by_id_or_label_prefix() {
    for (words, id) in [
        ("/model op", "opus"),
        ("/model Sonnet", "sonnet"),
        ("/model HAIKU", "haiku"),
    ] {
        let mut r = flying();
        let step = typed(&mut r, words, &Sees(models()));
        assert!(step.out.is_empty(), "{words}");
        assert_eq!(
            step.to_tab,
            vec![ToTab::Choose {
                tab: TAB,
                pick: Pick::Model(id.into())
            }],
            "{words}"
        );
    }
}

#[test]
fn an_ambiguous_or_unknown_model_lists_the_choices() {
    let mut v = models();
    v.models.push(Choice {
        id: "opus-plan".into(),
        label: "Opus Plan".into(),
    });
    assert_eq!(
        reply("/model opu", v.clone()),
        "Several match “opu”. Pick one:"
    );
    assert_eq!(reply("/model gpt", v), "No model matches “gpt”. Pick one:");
    // An exact id wins over a longer one it begins.
    let mut r = flying();
    let mut v = models();
    v.models.push(Choice {
        id: "opus-plan".into(),
        label: "Opus Plan".into(),
    });
    assert_eq!(
        typed(&mut r, "/model opus", &Sees(v)).to_tab,
        vec![ToTab::Choose {
            tab: TAB,
            pick: Pick::Model("opus".into())
        }]
    );
}

#[test]
fn modes_work_the_same_way() {
    assert_eq!(reply("/mode", models()), "Mode: Default. Pick one:");
    let mut r = flying();
    assert_eq!(
        typed(&mut r, "/mode acc", &Sees(models())).to_tab,
        vec![ToTab::Choose {
            tab: TAB,
            pick: Pick::Mode("acceptEdits".into())
        }]
    );
    assert_eq!(
        reply("/mode nope", models()),
        "No mode matches “nope”. Pick one:"
    );
}

#[test]
fn a_tab_with_no_models_says_so() {
    assert_eq!(reply("/model", view()), "This agent offers no models here.");
    assert_eq!(reply("/mode", view()), "This agent offers no modes here.");
}

#[test]
fn a_gone_tab_says_so() {
    struct Gone;
    impl crate::Look for Gone {
        fn view(&self, _tab: fuxx_base::ids::TabId) -> Option<TabView> {
            None
        }
    }
    let mut r = flying();
    let out = typed(&mut r, "/status", &Gone).out;
    assert_eq!(posts(&out), ["That tab is gone."]);
}

#[test]
fn clear_and_compact_in_a_remote_topic_run_in_the_tab() {
    use crate::PhoneRun;
    for (words, run) in [("/clear", PhoneRun::Clear), ("/compact", PhoneRun::Compact)] {
        let mut r = flying();
        let step = typed(&mut r, words, &Sees(view()));
        assert_eq!(step.to_tab, vec![ToTab::Run { tab: TAB, run }], "{words}");
        assert!(step.out.is_empty(), "{words}");
    }
}
