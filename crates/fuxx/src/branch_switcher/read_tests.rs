use std::collections::HashSet;

use fuxx_git::branch_list::{Mark, Row, Target};

use super::*;
use crate::branch_switcher::test_kit::{Kit, snapshot};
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
