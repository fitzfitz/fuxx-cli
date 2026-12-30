use std::collections::HashSet;
use std::path::PathBuf;

use fuxx_git::branch_list::{FileState, Head, Target};
use fuxx_git::branches::Snapshot;
use fuxx_git::worktrees::Base;

use super::super::act::Facts;
use super::super::foot::Lit;
use super::super::switch::Fact;
use super::super::test_kit::{Kit, Repo, Told, on_origin, snapshot};
use crate::branch_switcher::Step;

/// The default branch is main.
fn facts() -> Facts {
    Facts {
        base: Some(Base {
            name: "main".into(),
            refs: vec!["refs/heads/main".into()],
        }),
        held: Some(HashSet::new()),
        ..Facts::default()
    }
}

/// On feat, beside main.
fn on_feat() -> Snapshot {
    snapshot("feat", &["feat", "main"])
}

fn kit(snapshot: Snapshot) -> Kit {
    let mut kit = Kit::seeded(snapshot);
    kit.know(facts());
    kit
}

/// What the question says, its title first; none: no question.
fn asked(kit: &mut Kit) -> Option<Vec<String>> {
    kit.read(|p| match &p.step {
        Step::Ask(ask) => {
            let facts = ask.facts.iter().map(Fact::words);
            Some(
                std::iter::once(ask.subject.name().to_string())
                    .chain(facts)
                    .collect(),
            )
        }
        _ => None,
    })
}

#[test]
fn enter_before_the_read_creates_nothing() {
    let mut kit = Kit::unread(false);
    kit.write("fix");
    kit.keys("enter cmd-enter tab");
    assert!(kit.lines().is_empty() && kit.events().is_empty());
    assert!(kit.read(|p| p.step == Step::List));
    kit.update(|p, cx| p.got_snapshot(Some(on_feat()), false, cx));
    assert_eq!(kit.read(|p| p.query.clone()), "fix", "the text stays");
    assert_eq!(
        kit.lines(),
        ["+ fix", "? fix"],
        "and its row comes with the read"
    );
}

#[test]
fn a_name_nobody_has_can_be_made() {
    let mut kit = Kit::seeded(Snapshot {
        origin: vec![on_origin("fix-login")],
        ..on_feat()
    });
    kit.know(facts());
    let mut lines = |text: &str| {
        kit.keys("cmd-a backspace");
        kit.write(text);
        kit.lines()
    };
    assert_eq!(lines("my fix"), ["+ my-fix", "? my-fix"]);
    assert_eq!(lines("main"), ["[Local]", "main"], "it is there");
    assert_eq!(lines("feat"), Vec::<String>::new(), "you are on it");
    assert_eq!(lines("fix login"), ["[On origin]", "fix-login"]);
    assert_eq!(
        lines("fix"),
        ["[On origin]", "fix-login", "[New]", "+ fix", "? fix"]
    );
    // With no origin nothing can be checked out from it.
    let mut kit = Kit::seeded(Snapshot {
        has_origin: false,
        ..on_feat()
    });
    kit.write("fix");
    assert_eq!(kit.lines(), ["+ fix"]);
}

#[test]
fn with_no_commit_there_is_nothing_to_start_from() {
    let mut kit = kit(Snapshot {
        head: Head::Unborn("main".into()),
        local: Vec::new(),
        ..on_feat()
    });
    kit.write("fix");
    assert_eq!(kit.lines(), ["? fix"]);
}

#[test]
fn tab_goes_round_where_it_starts() {
    let from = |kit: &mut Kit| kit.read(|p| p.stem().map(|s| s.name().to_string()));
    let mut feat = kit(on_feat());
    feat.write("fix");
    assert_eq!(from(&mut feat).as_deref(), Some("main"));
    feat.keys("tab");
    assert_eq!(from(&mut feat).as_deref(), Some("feat"));
    feat.write("-it");
    assert_eq!(from(&mut feat).as_deref(), Some("feat"), "typing keeps it");
    feat.keys("tab");
    assert_eq!(from(&mut feat).as_deref(), Some("main"));

    let mut main = kit(snapshot("main", &["feat", "main"]));
    main.write("fix");
    main.keys("tab");
    assert_eq!(
        from(&mut main).as_deref(),
        Some("main"),
        "nothing to choose"
    );
    let mut lost = kit(on_feat());
    lost.know(Facts::default());
    lost.write("fix");
    assert_eq!(
        from(&mut lost).as_deref(),
        Some("feat"),
        "no default branch"
    );
}

#[test]
fn a_bad_name_says_why_and_enter_does_nothing() {
    let mut kit = kit(snapshot("feat/x", &["feat/x", "main"]));
    let mut why = |text: &str| {
        kit.keys("cmd-a backspace");
        kit.write(text);
        // Its own line, not a branch the text finds.
        kit.update(|p, _| p.light_target(&Target::Local(text.into())));
        assert!(matches!(kit.read(|p| p.lit()), Lit::New { bad: true, .. }));
        kit.keys("enter cmd-enter");
        assert!(
            kit.read(|p| p.step == Step::List && p.busy.is_none()),
            "{text}"
        );
        kit.read(|p| p.bad_new(&fuxx_git::branch_name::tidy(text)))
    };
    let main = why("Main");
    assert_eq!(main.as_deref(), Some("A branch has this name"));
    assert_eq!(why("feat").as_deref(), Some("Branch feat/x is in the way"));
}

#[test]
fn git_says_which_names_it_takes() {
    let Some(repo) = Repo::new("names") else {
        return println!("skipped: no git");
    };
    let mut kit = Kit::real(&repo.root);
    kit.write("a..b");
    let bad = |kit: &mut Kit, name: &str| kit.read(|p| p.bad_new(name));
    assert_eq!(
        bad(&mut kit, "a..b").as_deref(),
        Some("git doesn't take this name")
    );
    kit.keys("enter");
    assert!(kit.read(|p| p.step == Step::List));
    kit.keys("backspace backspace backspace");
    assert_eq!(bad(&mut kit, "a"), None);
}

#[test]
fn it_asks_and_then_makes_it() {
    let mut kit = kit(Snapshot {
        dirty: [(PathBuf::from("a.txt"), FileState::Modified)].into(),
        ..on_feat()
    });
    kit.write("fix");
    kit.keys("enter");
    assert_eq!(
        asked(&mut kit).expect("the question"),
        [
            "fix",
            "A new branch, from main",
            "1 uncommitted file comes along"
        ]
    );
    kit.keys("escape");
    assert_eq!(kit.lit().as_deref(), Some("fix"), "its row is still lit");
    kit.keys("enter enter");
    assert_eq!(kit.events(), [Told::Switched]);
}

/// The commits on no branch are on the new one, when it starts on them.
#[test]
fn a_branch_where_you_are_keeps_your_commits() {
    let mut kit = kit(Snapshot {
        head: Head::Detached("abc1234".into()),
        orphans: 2,
        ..on_feat()
    });
    kit.write("fix");
    kit.keys("enter");
    let from_main = asked(&mut kit).expect("the question");
    assert_eq!(from_main.len(), 3, "they'd be lost: {from_main:?}");
    kit.keys("escape tab enter");
    assert_eq!(
        asked(&mut kit).expect("the question"),
        ["fix", "A new branch, from abc1234"]
    );
}

#[test]
fn on_a_real_repository() {
    let Some(repo) = Repo::new("create") else {
        return println!("skipped: no git");
    };
    repo.git(&["switch", "-q", "-c", "feat"]);
    repo.commit("a.txt", "two\n");
    std::fs::write(repo.root.join("a.txt"), "three\n").expect("change it");
    let mut kit = Kit::real(&repo.root);
    kit.write("fix it");
    // main has another a.txt than the one that is changed here.
    kit.keys("enter");
    let way = kit.read(|p| match &p.step {
        Step::Way(way) => way.files.len(),
        other => panic!("{other:?}"),
    });
    assert_eq!(way, 1);
    assert_eq!(repo.branches(), ["feat", "main"], "nothing made");
    // From feat nothing is in the way.
    kit.keys("escape tab enter");
    assert_eq!(
        asked(&mut kit).expect("the question")[1],
        "A new branch, from feat"
    );
    kit.keys("enter");
    assert_eq!(kit.events(), [Told::Switched]);
    assert_eq!((repo.on().as_str(), repo.branches().len()), ("fix-it", 3));
}

/// A branch of its name came meanwhile: git's no is said in the foot, over a list read again.
#[test]
fn a_name_taken_meanwhile_is_refused() {
    let Some(repo) = Repo::new("create-taken") else {
        return println!("skipped: no git");
    };
    let mut kit = Kit::real(&repo.root);
    kit.write("fix");
    kit.keys("enter");
    repo.git(&["branch", "fix"]);
    kit.keys("enter");
    assert_eq!(kit.said().as_deref(), Some("A branch has this name"));
    assert!(kit.events().is_empty() && repo.on() == "main");
    assert_eq!(kit.lines(), ["[Local]", "fix"]);
}

/// The look round tells which branch is the default: a new one waits for it.
#[test]
fn enter_before_the_look_waits_for_it() {
    let mut kit = Kit::seeded(on_feat());
    kit.with_tabs();
    kit.write("fix");
    // There is no repository to ask about the name.
    kit.update(|p, _| p.checked = Some(("fix".into(), true)));
    kit.keys("enter");
    assert!(kit.read(|p| p.busy.is_some() && p.step == Step::List));
    kit.know(facts());
    assert_eq!(
        asked(&mut kit).expect("the question")[1],
        "A new branch, from main"
    );
}
