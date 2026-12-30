use std::collections::HashSet;
use std::path::{Path, PathBuf};

use fuxx_git::branch_list::{Mark, Row, Target};

use super::*;
use crate::branch_switcher::Line;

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
        Line::OriginHeading,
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

#[test]
fn before_the_list_is_drawn_the_rows_that_fit_are_in_view() {
    // 420 pt at most, 30 pt a row (28 + 2): 14 lines.
    assert_eq!(unlaid_view(), 0..=13);
}

#[test]
fn only_programs_in_folders_of_the_repo_are_named() {
    let running = vec![
        (PathBuf::from("/nonexistent/repo/src"), "claude".to_string()),
        (PathBuf::from("/nonexistent/repo-2"), "vim".to_string()),
        (PathBuf::from("/nonexistent/repo"), "a program".to_string()),
    ];
    assert_eq!(
        programs_under(&running, Path::new("/nonexistent/repo")),
        ["claude", "a program"]
    );
    assert!(programs_under(&[], Path::new("/nonexistent/repo")).is_empty());
}

#[test]
fn running_folders_resolve_to_real_paths() {
    let base = fuxx_base::test_temp::dir("fuxx-resolved");
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let link = base.join("link");
    std::os::unix::fs::symlink(&root, &link).unwrap();
    let real = std::fs::canonicalize(&root).unwrap();
    let got = resolved(vec![
        (link.clone(), "claude".into()),
        (PathBuf::from("/nonexistent/x"), "vim".into()),
    ]);
    assert_eq!(got[0].0, real, "through a symlink");
    assert_eq!(got[1].0, Path::new("/nonexistent/x"), "unresolved stays");
    assert_eq!(programs_under(&got, &real), ["claude"]);
    let _ = std::fs::remove_dir_all(&base);
}
