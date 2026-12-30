use super::*;

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

const HOME: &str = "/home/me";

fn shown(rows: &[PickerRow]) -> Vec<String> {
    rows.iter()
        .map(|r| match r {
            PickerRow::Heading(h) => format!("# {h}"),
            PickerRow::Folder { shown, current, .. } => {
                format!("{shown}{}", if *current { " \u{2713}" } else { "" })
            }
            PickerRow::ThisComputer => "This Computer \u{25b8}".into(),
            PickerRow::NewProject => NEW_PROJECT.into(),
            PickerRow::NoProject => NO_PROJECT.into(),
        })
        .collect()
}

/// The 2026-11-25 chores (mockup A): a row leads with the folder's name, its place under it.
#[test]
fn a_folder_reads_name_then_place() {
    let home = Some(Path::new("/Users/me"));
    let w = |p: &str| folder_words(Path::new(p), home);
    assert_eq!(
        w("/Users/me/code/fuxx-cli"),
        ("fuxx-cli".into(), "~/code".into())
    );
    assert_eq!(w("/Users/me"), ("Home".into(), "~".into()));
    assert_eq!(w("/"), ("/".into(), String::new()));
    assert_eq!(w("/opt/x"), ("x".into(), "/opt".into()));
    assert_eq!(w("/Users/me/a"), ("a".into(), "~".into()));
}

/// Recent's rows carry ⌘1… in order; This Computer's none.
#[test]
fn recent_rows_get_cmd_digits() {
    let recent: Vec<PathBuf> = (1..=8).map(|i| p(&format!("{HOME}/r{i}"))).collect();
    let keys = |rows: &[PickerRow]| -> Vec<Option<u8>> {
        rows.iter()
            .filter_map(|r| match r {
                PickerRow::Folder { shortcut, .. } => Some(*shortcut),
                _ => None,
            })
            .collect()
    };
    let rows = picker_rows("", &recent, &[], &p("/x"), Some(Path::new(HOME)), |_| true);
    assert_eq!(keys(&rows), (1..=8).map(Some).collect::<Vec<_>>());
    let computer = vec![p(&format!("{HOME}/r1-other"))];
    let rows = picker_rows(
        "r1",
        &recent,
        &computer,
        &p("/x"),
        Some(Path::new(HOME)),
        |_| true,
    );
    assert_eq!(
        keys(&rows),
        [Some(1), None],
        "Recent's r1, then This Computer's"
    );
}

/// ↑/↓ move between the rows you can pick, never onto a heading, and stop at the ends.
#[test]
fn arrows_skip_headings() {
    let rows = picker_rows("", &[p("/a"), p("/b")], &[], &p("/x"), None, |_| true);
    // # Recent, /a, /b, This Computer, New Project, No Project
    assert!(matches!(rows[0], PickerRow::Heading(_)));
    assert_eq!(moved(&rows, None, true), Some(1));
    assert_eq!(moved(&rows, Some(1), true), Some(2));
    assert_eq!(moved(&rows, Some(5), true), Some(5), "stays on the last");
    assert_eq!(moved(&rows, Some(1), false), Some(1), "stays on the first");
    assert_eq!(moved(&rows, Some(3), false), Some(2));
    assert_eq!(moved(&[], None, true), None);
}

#[test]
fn recent_keeps_eight_newest_first_without_twins() {
    let mut r = RecentFolders::default();
    for i in 0..10 {
        r.push(p(&format!("/f{i}")));
    }
    assert_eq!(r.folders().len(), RECENT_MAX);
    assert_eq!(r.folders()[0], p("/f9"), "newest first");
    assert_eq!(r.folders()[7], p("/f2"), "the oldest went");
    r.push(p("/f5"));
    assert_eq!(r.folders()[0], p("/f5"), "pushed again: the newest");
    assert_eq!(
        r.folders().iter().filter(|f| **f == p("/f5")).count(),
        1,
        "once"
    );
    assert_eq!(r.folders().len(), RECENT_MAX);
    // As saved: newest first, twins and the overflow dropped (the newest place kept).
    let saved: Vec<PathBuf> = ["/a", "/b", "/a", "/c", "/d", "/e", "/f", "/g", "/h", "/i"]
        .map(p)
        .to_vec();
    let back = RecentFolders::from_saved(saved);
    assert_eq!(
        back.folders(),
        ["/a", "/b", "/c", "/d", "/e", "/f", "/g", "/h"].map(p)
    );
}

#[test]
fn recent_skips_missing_folders() {
    let home = p(HOME);
    let recent = [p("/home/me/code/my-app"), p("/home/me/gone")];
    let rows = picker_rows(
        "",
        &recent,
        &[],
        Path::new("/elsewhere"),
        Some(&home),
        |f| f != Path::new("/home/me/gone"),
    );
    assert_eq!(
        shown(&rows),
        [
            "# Recent",
            "~/code/my-app",
            "This Computer \u{25b8}",
            "New Project",
            "No Project"
        ]
    );
    // None left: no Recent heading.
    let rows = picker_rows("", &recent, &[], Path::new("/x"), Some(&home), |_| false);
    assert_eq!(
        shown(&rows),
        ["This Computer \u{25b8}", "New Project", "No Project"]
    );
}

#[test]
fn search_filters_every_section() {
    let home = p(HOME);
    let recent = [p("/home/me/code/my-app"), p("/home/me/code/scratch")];
    let computer = [
        p("/home/me/code/my-app"),
        p("/home/me/code/scratch"),
        p("/home/me/code/notes"),
        p("/srv/screens"),
    ];
    let rows = |q: &str| {
        shown(&picker_rows(
            q,
            &recent,
            &computer,
            Path::new("/x"),
            Some(&home),
            |_| true,
        ))
    };
    assert_eq!(
        rows("scr"),
        [
            "# Recent",
            "~/code/scratch",
            "# This Computer",
            "/srv/screens"
        ],
        "Recent, then This Computer's others; no project row matches"
    );
    assert_eq!(
        rows("notes"),
        ["# This Computer", "~/code/notes"],
        "an empty Recent loses its heading"
    );
    assert_eq!(rows("new"), ["New Project"]);
    // Fuzzy: letters in order, so "no" is in both project rows' words.
    assert_eq!(rows("no pro"), ["New Project", "No Project"]);
    assert!(rows("zzz").is_empty());
    // Blank is no search.
    assert_eq!(rows("  "), rows(""));
}

#[test]
fn rows_mark_the_current_folder() {
    let home = p(HOME);
    let recent = [p("/home/me/code/my-app"), p("/home/me/code/scratch")];
    let rows = picker_rows(
        "",
        &recent,
        &[],
        Path::new("/home/me/code/scratch"),
        Some(&home),
        |_| true,
    );
    let mut first = folder_row(&recent[0], Path::new("/x"), Some(&home));
    if let PickerRow::Folder { shortcut, .. } = &mut first {
        *shortcut = Some(1);
    }
    assert_eq!(rows[1], first);
    assert_eq!(
        rows[2],
        PickerRow::Folder {
            path: recent[1].clone(),
            shown: "~/code/scratch".into(),
            name: "scratch".into(),
            place: "~/code".into(),
            current: true,
            shortcut: Some(2),
        }
    );
    assert_eq!(
        shown(&rows)[..3],
        ["# Recent", "~/code/my-app", "~/code/scratch \u{2713}"]
    );
}

#[test]
fn a_folder_is_listed_once_checked_off_the_ui_thread() {
    let dir = fuxx_base::test_temp::dir("fuxx-test-there");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let gone = dir.join("gone");
    let mut checks = FolderChecks::default();
    assert!(!checks.exists(&dir), "not checked yet: not listed");
    let asked = checks.begin(&[dir.clone(), gone.clone(), dir.clone()]);
    assert_eq!(asked, Some(vec![dir.clone(), gone.clone()]), "each once");
    assert_eq!(
        checks.begin(std::slice::from_ref(&dir)),
        None,
        "one check at a time"
    );
    // The disk is read by `check` (a background thread's work), not by `exists`.
    checks.done(FolderChecks::check(asked.unwrap()));
    assert!(checks.exists(&dir));
    assert!(!checks.exists(&gone), "a folder that isn't there");
    assert_eq!(
        checks.begin(&[dir.clone(), gone.clone()]),
        None,
        "known: not checked again"
    );
    let new = dir.join("new");
    assert_eq!(checks.begin(&[dir.clone(), new.clone()]), Some(vec![new]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn computer_folders_dedupe() {
    let projects = [p("/home/me/code/scratch"), p("/home/me/code/my-app")];
    let agent = [
        p("/home/me/code/my-app"),
        p("/home/me/code/notes"),
        p("/home/me/code/scratch"),
    ];
    assert_eq!(
        computer_folders(&projects, &agent),
        [
            "/home/me/code/my-app",
            "/home/me/code/notes",
            "/home/me/code/scratch"
        ]
        .map(p)
    );
    assert!(computer_folders(&[], &[]).is_empty());
}

/// The rows made again (the caret's blink): the lit one is found where it is now, a folder by its path.
#[test]
fn the_lit_row_is_found_again() {
    let make = |recent: &[PathBuf], computer: &[PathBuf], current: &str| {
        picker_rows("", recent, computer, &p(current), None, |_| true)
    };
    // # Recent, /a, /b, This Computer, New Project, No Project
    let old = make(&[p("/a"), p("/b")], &[], "/x");
    assert_eq!(still_at(&old, 2, &old), Some(2));
    let new = make(&[p("/c"), p("/a"), p("/b")], &[], "/b");
    assert_eq!(still_at(&old, 2, &new), Some(3), "one more, and /b current");
    assert_eq!(still_at(&old, 4, &new), Some(5), "New Project");
    let gone = make(&[p("/a")], &[], "/x");
    assert_eq!(still_at(&old, 2, &gone), None);
    assert_eq!(still_at(&old, 99, &new), None);
}
