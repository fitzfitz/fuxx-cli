use std::collections::HashSet;

use fuxx_git::branch_list::{Mark, Row, Target};

use gpui::{point, px};

use super::super::act::{Facts, There};
use super::super::test_kit::{Kit, Repo, Told, snapshot};
use super::*;
use crate::branch_switcher::{Group, Line};

fn row(name: &str, mark: Mark, origin: bool) -> Row {
    Row {
        target: if origin {
            Target::Origin(name.into())
        } else {
            Target::Local(name.into())
        },
        label: name.into(),
        mark,
        conflict: None,
        origin_section: origin,
        subject: String::new(),
        date: 0,
        author: None,
        worktree: None,
    }
}

fn names(targets: &[Target]) -> Vec<&str> {
    targets.iter().map(Target::name).collect()
}

#[test]
fn only_rows_in_view_are_counted_and_each_once() {
    let rows = vec![
        row("main", Mark::Current, false),
        row("a", Mark::LocalOnly, false),
        row("b", Mark::Even, false),
        row("c", Mark::Even, false),
        row("x", Mark::None, true),
    ];
    let lines = vec![
        Line::Row(0),
        Line::Row(1),
        Line::Row(2),
        Line::Row(3),
        Line::Heading(Group::Origin),
        Line::Row(4),
        Line::Typed("zzz".into()),
    ];
    let none = HashSet::new();
    // Lines 0-2 in view: the current branch is never counted.
    assert_eq!(names(&to_count(&lines, &rows, 0..=2, &none, 4)), ["a", "b"]);
    // Scrolled down: the heading and the typed name aren't branches to count.
    assert_eq!(names(&to_count(&lines, &rows, 3..=6, &none, 4)), ["c", "x"]);
    // Asked already (running or answered): not again.
    let asked: HashSet<String> = ["a".to_string()].into_iter().collect();
    assert_eq!(
        names(&to_count(&lines, &rows, 0..=6, &asked, 4)),
        ["b", "c", "x"]
    );
    // Room for one more count: one.
    assert_eq!(names(&to_count(&lines, &rows, 0..=6, &none, 1)), ["a"]);
    assert!(to_count(&lines, &rows, 0..=6, &none, 0).is_empty());
}

/// A read with fewer branches, or others before it: the lit branch stays lit; one that is gone leaves the light in the
/// list.
#[test]
fn the_light_stays_on_its_branch() {
    let read = |kit: &mut Kit, all: &[&str]| {
        let read = snapshot("main", all);
        kit.update(|p, cx| p.got_snapshot(Some(read), false, cx));
        kit.lit()
    };
    let mut kit = Kit::seeded(snapshot("main", &["main", "a", "b", "c"]));
    kit.keys("down");
    assert_eq!(kit.lit().as_deref(), Some("b"));
    assert_eq!(read(&mut kit, &["main", "b", "c"]).as_deref(), Some("b"));
    kit.keys("down");
    assert_eq!(read(&mut kit, &["main", "b"]).as_deref(), Some("b"));
}

/// However many branches there are, a frame draws those in view; so too where a read left fewer than it was scrolled past.
#[test]
fn only_the_lines_in_view_are_drawn() {
    let names: Vec<String> = (0..2000).map(|i| format!("b{i:04}")).collect();
    let read = |n: usize| {
        let all = names[..n].iter().map(String::as_str);
        snapshot("main", &["main"].into_iter().chain(all).collect::<Vec<_>>())
    };
    let mut kit = Kit::seeded(read(2000));
    // Line 0 is the heading.
    let drawn = |kit: &mut Kit| ["1", "20", "40", "1000", "2000"].map(|at| kit.drawn(at));
    assert_eq!(drawn(&mut kit), [true, false, false, false, false]);
    kit.keys("up");
    assert_eq!(drawn(&mut kit), [false, false, false, false, true]);
    kit.update(|p, cx| p.got_snapshot(Some(read(40)), false, cx));
    assert_eq!(drawn(&mut kit), [false, false, true, false, false]);
}

/// The box of a row being renamed keeps the keyboard, and what was typed, while the list is scrolled past it.
#[test]
fn a_row_being_renamed_stays_drawn() {
    let names: Vec<String> = (0..200).map(|i| format!("b{i:03}")).collect();
    let all = names.iter().map(String::as_str);
    let all: Vec<&str> = ["main"].into_iter().chain(all).collect();
    let mut kit = Kit::seeded(snapshot("main", &all));
    kit.know(Facts {
        held: Some(HashSet::new()),
        ..Facts::default()
    });
    kit.keys("right up enter");
    kit.write("new");
    kit.update(|p, _| p.scroll.set_offset(point(px(0.0), px(-4000.0))));
    assert_eq!(["1", "2"].map(|at| kit.drawn(at)), [true, false]);
    kit.write("er");
    let typed = kit.update(|p, cx| {
        let rename = p.rename.as_ref()?;
        Some(rename.input.read(cx).text().to_string())
    });
    assert_eq!(typed.as_deref(), Some("newer"));
}

/// `git clone --bare` and worktrees beside it: git says the default branch is checked out in the repository's own folder,
/// where nobody works, and switches to it all the same.
#[test]
fn a_bare_repositorys_branch_can_be_chosen() {
    let Some(repo) = Repo::new("bare") else {
        return println!("skipped: no git");
    };
    let bare = repo.root.join(".git/b.git");
    let bare = bare.to_str().expect("a path");
    repo.git(&["clone", "-q", "--bare", ".", bare]);
    let at = repo.root.join(".git/wt");
    let add = ["worktree", "add", "-q", "-b", "x"];
    let git_dir = format!("--git-dir={bare}");
    repo.git(
        &[
            &[git_dir.as_str()],
            &add[..],
            &[at.to_str().expect("a path")],
        ]
        .concat(),
    );
    let mut kit = Kit::real(&at);
    assert_eq!(kit.lit().as_deref(), Some("main"));
    kit.keys("enter");
    assert!(kit.read(|p| matches!(p.step, Step::Ask(_))), "the question");
    // It has no main folder to put one in.
    kit.keys("escape cmd-enter");
    let no = Some("No worktree can be made here");
    assert_eq!(kit.said().as_deref(), no);
    kit.keys("enter enter");
    assert_eq!(kit.events(), [Told::Switched]);
}

#[test]
fn enter_on_a_worktree_being_made_says_so() {
    let mut read = snapshot("main", &["main", "x"]);
    read.local[1].worktree = Some("/r/x".into());
    let mut kit = Kit::seeded(read);
    kit.update(|p, _| {
        p.facts = Some(Facts {
            at: [("/r/x".into(), There::Making)].into(),
            ..Facts::default()
        });
    });
    kit.keys("enter");
    assert_eq!(
        kit.said().as_deref(),
        Some("Its worktree is still being made")
    );
}
