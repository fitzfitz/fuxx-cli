use std::collections::HashSet;
use std::path::PathBuf;

use fuxx_git::branch_list::{Mark as Behind, RemoteRef, Track};
use fuxx_git::worktrees::Base;
use gpui::Modifiers;

use super::super::test_kit::{Kit, branch, snapshot};
use super::*;
use crate::branch_switcher::Step;

fn base() -> Base {
    Base {
        name: "main".into(),
        refs: vec!["refs/heads/main".into()],
    }
}

fn facts(merged: &[&str], held: Option<&[&str]>) -> Facts {
    let set = |all: &[&str]| all.iter().map(|n| n.to_string()).collect::<HashSet<_>>();
    Facts {
        base: Some(base()),
        merged: set(merged),
        held: held.map(set),
        ..Facts::default()
    }
}

/// The menu of `b`'s row as it reads: `label (keys)`, `label: why`, `-` between its parts.
struct Case<'a> {
    b: &'a LocalRef,
    act: Act,
    facts: Option<Facts>,
    origin: &'a [RemoteRef],
    who: Option<(&'a str, Status)>,
    ahead: Option<Option<u32>>,
}

impl Case<'_> {
    fn of(b: &LocalRef) -> Case<'_> {
        Case {
            b,
            act: Act::Ask,
            facts: Some(facts(&[], Some(&[]))),
            origin: &[],
            who: None,
            ahead: Some(Some(2)),
        }
    }

    fn told(&self) -> Vec<String> {
        let who = self.who.map(|(name, status)| (name.to_string(), status));
        let of = Of {
            act: &self.act,
            branch: Some(self.b),
            facts: self.facts.as_ref(),
            origin: self.origin,
            who: who.as_ref(),
            ahead: self.ahead,
        };
        items(&of).iter().map(Item::said).collect()
    }

    /// Why the item `label` can't be chosen.
    fn why(&self, label: &str) -> Option<String> {
        let all = self.told();
        let one = all.iter().find(|item| item.starts_with(label));
        let one = one.unwrap_or_else(|| panic!("no {label} in {all:?}"));
        one.split_once(": ").map(|(_, why)| why.to_string())
    }
}

#[test]
fn a_branch_has_all_of_it() {
    let b = branch("feat");
    let merged = Case {
        facts: Some(facts(&["feat"], Some(&[]))),
        ..Case::of(&b)
    };
    assert_eq!(
        merged.told(),
        [
            "Switch (↵)",
            "Open in a worktree… (⌘↵)",
            "-",
            "Copy name",
            "Rename",
            "-",
            "Delete…",
        ]
    );
    let first = |act| {
        Case {
            act,
            ..Case::of(&b)
        }
        .told()[..2]
            .to_vec()
    };
    assert_eq!(
        first(Act::Way),
        ["See what's in the way (↵)", "Open in a worktree… (⌘↵)"]
    );
    assert_eq!(first(Act::GoTo(0)), ["Go there (↵)", "-"]);
    let at = PathBuf::from("/w");
    assert_eq!(
        first(Act::OpenWith(at.clone())),
        ["Open in a worktree… (↵)", "-"]
    );
    // Its worktree's folder is gone, or nobody knows yet who is in it.
    assert_eq!(first(Act::Missing(at)), ["Copy name", "Rename"]);
    assert_eq!(first(Act::Wait), ["Copy name", "Rename"]);
}

#[test]
fn origin_s_can_only_be_opened_and_copied() {
    let of = Of {
        act: &Act::Ask,
        branch: None,
        facts: None,
        origin: &[],
        who: None,
        ahead: None,
    };
    let all: Vec<String> = items(&of).iter().map(Item::said).collect();
    assert_eq!(
        all,
        ["Switch (↵)", "Open in a worktree… (⌘↵)", "-", "Copy name"]
    );
}

#[test]
fn why_it_keeps_its_name() {
    let (main, feat) = (branch("main"), branch("feat"));
    let why = |case: Case| case.why("Rename");
    assert_eq!(why(Case::of(&feat)), None);
    let default = "The default branch keeps its name";
    assert_eq!(why(Case::of(&main)).as_deref(), Some(default));
    let tracks = LocalRef {
        upstream: Some("origin/feat".into()),
        track: Track::Even,
        ..branch("feat")
    };
    let there = Some("It is on origin too");
    assert_eq!(why(Case::of(&tracks)).as_deref(), there);
    let origin = [RemoteRef {
        name: "feat".into(),
        date: 0,
        subject: String::new(),
        author: String::new(),
    }];
    let same = Case {
        origin: &origin,
        ..Case::of(&feat)
    };
    assert_eq!(why(same).as_deref(), there);
    let who = |status| Case {
        who: Some(("Claude", status)),
        ..Case::of(&feat)
    };
    let works = "Claude is working in it";
    assert_eq!(why(who(Status::Working)).as_deref(), Some(works));
    let waits = "Claude waits for you in it";
    assert_eq!(why(who(Status::Waiting)).as_deref(), Some(waits));
    assert_eq!(why(who(Status::Idle)), None);
    let held = Case {
        facts: Some(facts(&[], Some(&["feat"]))),
        ..Case::of(&feat)
    };
    let rebase = Some("In the middle of a rebase");
    assert_eq!(why(held).as_deref(), rebase);
}

#[test]
fn why_it_stays() {
    let (main, feat) = (branch("main"), branch("feat"));
    let why = |case: Case| case.why("Delete").unwrap_or_default();
    assert_eq!(why(Case::of(&main)), "The default branch stays");
    let open = LocalRef {
        worktree: Some("/w".into()),
        ..branch("feat")
    };
    assert_eq!(why(Case::of(&open)), "Open in a worktree");
    let ahead = |n| Case {
        ahead: Some(n),
        ..Case::of(&feat)
    };
    assert_eq!(why(ahead(Some(2))), "2 commits aren't in main");
    assert_eq!(why(ahead(Some(1))), "1 commit isn't in main");
    assert_eq!(why(ahead(Some(0))), "");
    let cant_tell = "Can't tell if it is merged";
    assert_eq!(why(ahead(None)), cant_tell);
    let mut no_base = Case::of(&feat);
    no_base.facts = Some(Facts {
        held: Some(HashSet::new()),
        ..Facts::default()
    });
    assert_eq!(why(no_base), cant_tell);
    let held = Case {
        facts: Some(facts(&["feat"], Some(&["feat"]))),
        ..Case::of(&feat)
    };
    assert_eq!(why(held), "In the middle of a rebase");
}

#[test]
fn it_says_so_while_it_is_being_found_out() {
    let feat = branch("feat");
    let counts = Case {
        ahead: None,
        ..Case::of(&feat)
    };
    assert_eq!(counts.why("Delete").as_deref(), Some("…"));
    assert_eq!(counts.why("Rename"), None);
    let looks = Case {
        facts: None,
        ..Case::of(&feat)
    };
    assert_eq!(looks.why("Delete").as_deref(), Some("…"));
    assert_eq!(looks.why("Rename").as_deref(), Some("…"));
    // What needs no answer is said at once.
    let open = LocalRef {
        worktree: Some("/w".into()),
        ..branch("feat")
    };
    let counts = Case {
        ahead: None,
        ..Case::of(&open)
    };
    assert_eq!(counts.why("Delete").as_deref(), Some("Open in a worktree"));
}

/// main (you are on it), feat and old, all of old in main.
fn kit() -> Kit {
    let mut kit = Kit::seeded(snapshot("main", &["main", "feat", "old"]));
    kit.know(facts(&["old"], Some(&[])));
    kit.update(|p, _| {
        p.ahead.insert(branch("feat").commit, Some(2));
    });
    kit
}

#[test]
fn right_opens_it_only_at_the_end_of_the_text() {
    let mut kit = kit();
    kit.keys("right");
    assert!(kit.read(|p| p.menu.is_some()), "nothing typed: at the end");
    kit.keys("left");
    assert!(kit.read(|p| p.menu.is_none()), "← closes it");
    kit.write("fe");
    kit.keys("left right");
    assert!(
        kit.read(|p| p.menu.is_none()),
        "the caret's, back to the end"
    );
    kit.keys("right");
    assert!(kit.read(|p| p.menu.is_some()));
    // Typing goes nowhere meanwhile, and Esc leaves the popup open.
    kit.write("x");
    assert_eq!(kit.read(|p| p.query.clone()), "fe");
    kit.keys("escape");
    assert!(kit.read(|p| p.menu.is_none()) && kit.events().is_empty());
}

#[test]
fn the_keys_go_round_what_can_be_chosen() {
    let mut kit = kit();
    kit.keys("right");
    let lit = |kit: &mut Kit| kit.read(|p| p.menu_lit().map(|i| i.said()));
    assert_eq!(lit(&mut kit).as_deref(), Some("Switch (↵)"));
    kit.keys("up");
    // Delete can't be chosen: feat has commits main lacks.
    assert_eq!(lit(&mut kit).as_deref(), Some("Rename"));
    kit.keys("up");
    assert_eq!(lit(&mut kit).as_deref(), Some("Copy name"));
    kit.keys("enter");
    assert_eq!(kit.copied().as_deref(), Some("feat"));
    assert_eq!(kit.said().as_deref(), Some("Copied feat"));
    assert!(kit.read(|p| p.menu.is_none()) && kit.events().is_empty());
}

#[test]
fn its_first_does_what_enter_does() {
    let mut kit = kit();
    kit.keys("right enter");
    assert!(kit.read(|p| matches!(&p.step, Step::Ask(ask) if ask.subject.name() == "feat")));
    kit.keys("escape right down enter");
    assert!(kit.read(|p| matches!(&p.step, Step::Tree(tree) if tree.subject.name() == "feat")));
}

#[test]
fn a_right_click_and_the_dots_open_it() {
    let mut kit = kit();
    let old = kit.row("old");
    kit.right_click(old.center());
    assert_eq!(
        kit.read(|p| p.menu.as_ref().map(|m| m.target.name().to_string())),
        Some("old".into())
    );
    assert_eq!(kit.lit().as_deref(), Some("old"), "its row is lit");
    // A click elsewhere in the popup only closes it.
    let feat = kit.row("feat");
    kit.click(feat.center(), Modifiers::none());
    assert!(kit.read(|p| p.menu.is_none() && p.step == Step::List));
    let dots = kit.read(|p| p.dots_bounds.get()).expect("the lit row's");
    kit.click(dots.center(), Modifiers::none());
    assert!(kit.read(|p| p.menu.is_some()));
    // A click on it, out of the popup as it may be, is no click outside.
    let menu = kit.read(|p| p.menu_bounds.get()).expect("the menu's");
    kit.click(
        menu.origin + gpui::point(gpui::px(40.0), gpui::px(20.0)),
        Modifiers::none(),
    );
    assert!(kit.read(|p| matches!(p.step, Step::Ask(_))) && kit.events().is_empty());
}

/// Its branch is gone with a later read: so is its menu.
#[test]
fn it_goes_with_its_row() {
    let mut kit = kit();
    kit.keys("right");
    kit.update(|p, cx| p.got_snapshot(Some(snapshot("main", &["main", "old"])), false, cx));
    assert!(kit.read(|p| p.menu.is_none()));
}

#[test]
fn a_row_that_leads_nowhere_yet_still_has_one() {
    let mut there = snapshot("main", &["main", "feat"]);
    there.local[1].worktree = Some("/w".into());
    let mut kit = Kit::seeded(there);
    kit.update(|p, _| p.around.gone.insert("/w".into()));
    kit.know(facts(&[], Some(&[])));
    kit.keys("right");
    let all = kit.read(|p| p.menu_items().iter().map(Item::said).collect::<Vec<_>>());
    assert_eq!(
        all,
        ["Copy name", "Rename", "-", "Delete: Open in a worktree"]
    );
    assert!(matches!(
        kit.read(|p| p.rows[1].mark.clone()),
        Behind::LocalOnly
    ));
}

#[test]
fn it_goes_over_its_row_where_the_window_ends() {
    use super::super::menu_view::top_for;
    assert_eq!(top_for(100.0, 200.0, 640.0), (156.0, false));
    assert_eq!(top_for(400.0, 200.0, 640.0), (197.0, true));
    // No room at either side: never above the window.
    assert_eq!(top_for(100.0, 200.0, 300.0), (8.0, true));
}
