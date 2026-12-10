use super::*;
use fuxx_git::branch_list::Mark;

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
fn the_confirmation_warns_or_shows_a_typed_branchs_conflict() {
    let claude = vec!["Claude Code".to_string()];
    let local = || Target::Local("feature/rows".into());
    // Counted clean, 2 dirty files: both come along; Switch can be pressed.
    let c = confirmation(local(), Some(0), &claude, 2, 0);
    assert_eq!(
        c.lines,
        [
            "Switch to feature/rows?",
            "Claude Code is running in this folder",
            "2 uncommitted file(s) come along"
        ]
    );
    assert!(c.can_switch);
    // Unknown count: every dirty file is said to come along (git decides).
    assert_eq!(
        confirmation(local(), None, &[], 3, 0).lines,
        [
            "Switch to feature/rows?",
            "3 uncommitted file(s) come along"
        ]
    );
    // A clean tree and nothing running: the title alone, still asked.
    let c = confirmation(local(), Some(0), &[], 0, 0);
    assert_eq!(c.lines, ["Switch to feature/rows?"]);
    assert!(c.can_switch);
    // A typed branch that would conflict: its count in place of the warnings, no Switch.
    let c = confirmation(Target::Origin("fix".into()), Some(2), &claude, 5, 1);
    assert_eq!(c.lines, ["Switch to fix?", "conflict 2 file(s)"]);
    assert!(!c.can_switch);
    assert_eq!(c.target, Target::Origin("fix".into()));
}

#[test]
fn the_confirmation_warns_of_commits_on_no_branch() {
    let c = confirmation(Target::Local("main".into()), Some(0), &[], 1, 2);
    assert_eq!(
        c.lines,
        [
            "Switch to main?",
            "1 uncommitted file(s) come along",
            "2 commit(s) on no branch: after switching they are only in the reflog"
        ]
    );
    assert!(c.can_switch);
}

#[test]
fn a_folder_is_in_the_repo_by_its_path_or_its_real_path() {
    let base = fuxx_base::test_temp::dir("fuxx-in-repo");
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("repo");
    std::fs::create_dir_all(root.join("src")).unwrap();
    let link = base.join("link");
    std::os::unix::fs::symlink(&root, &link).unwrap();
    let real = std::fs::canonicalize(&root).unwrap();
    // git gives the real path; the folder may be the same one by another way in.
    assert!(in_repo(&real.join("src"), &real));
    assert!(in_repo(&real, &real));
    assert!(in_repo(&link.join("src"), &real), "through a symlink");
    assert!(!in_repo(&base, &real), "above it");
    assert!(
        !in_repo(&base.join("repo-2"), &real),
        "a sibling with a longer name"
    );
    assert!(!in_repo(Path::new("/nonexistent/x"), &real));
    let _ = std::fs::remove_dir_all(&base);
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

#[test]
fn a_rows_right_text_is_its_conflict_else_its_mark() {
    let mut r = row(
        "a",
        Mark::Diverged {
            ahead: 2,
            behind: 0,
        },
        false,
    );
    assert_eq!(right_text(&r).as_deref(), Some("\u{2191}2"));
    r.conflict = Some(0);
    assert_eq!(right_text(&r).as_deref(), Some("\u{2191}2"));
    r.conflict = Some(3);
    assert_eq!(right_text(&r).as_deref(), Some("conflict 3 file(s)"));
    assert_eq!(right_text(&row("x", Mark::None, true)), None);
}
