use super::*;

fn change(path: &str, kind: ChangeKind, before: Option<usize>, after: usize) -> Change {
    Change {
        path: PathBuf::from(path),
        kind,
        lines_before: before,
        lines_after: after,
    }
}

fn renamed(from: &str) -> ChangeKind {
    ChangeKind::Renamed {
        from: PathBuf::from(from),
    }
}

#[test]
fn added_over_800_fails() {
    let verdict = judge(&change("src/a.rs", ChangeKind::Added, None, 801));
    assert_eq!(
        verdict,
        Verdict::Fail("src/a.rs: 801 lines (new file, cap 800)".into())
    );
}

#[test]
fn added_at_800_only_warns() {
    let verdict = judge(&change("src/a.rs", ChangeKind::Added, None, 800));
    assert!(matches!(verdict, Verdict::Warn(_)), "{verdict:?}");
}

#[test]
fn added_over_400_warns() {
    let verdict = judge(&change("src/a.rs", ChangeKind::Added, None, 401));
    assert_eq!(
        verdict,
        Verdict::Warn("src/a.rs: 401 lines (new file, soft cap 400)".into())
    );
}

#[test]
fn added_at_400_is_ok() {
    assert_eq!(
        judge(&change("src/a.rs", ChangeKind::Added, None, 400)),
        Verdict::Ok
    );
}

#[test]
fn test_files_are_exempt() {
    for path in ["a/tests.rs", "a/foo_tests.rs", "a/tests/x.rs", "tests/x.rs"] {
        assert_eq!(
            judge(&change(path, ChangeKind::Added, None, 5000)),
            Verdict::Ok,
            "{path}"
        );
        assert_eq!(
            judge(&change(path, ChangeKind::Modified, Some(10), 5000)),
            Verdict::Ok,
            "{path}"
        );
    }
}

#[test]
fn existing_file_growing_51_fails() {
    let verdict = judge(&change("src/a.rs", ChangeKind::Modified, Some(100), 151));
    assert_eq!(
        verdict,
        Verdict::Fail("src/a.rs: grew by 51 lines (existing file, cap +50)".into())
    );
}

#[test]
fn existing_file_growing_50_is_ok() {
    assert_eq!(
        judge(&change("src/a.rs", ChangeKind::Modified, Some(100), 150)),
        Verdict::Ok
    );
}

#[test]
fn renamed_file_is_judged_against_its_old_size() {
    assert_eq!(
        judge(&change(
            "crates/fuxx/src/a.rs",
            renamed("src/a.rs"),
            Some(1200),
            1200
        )),
        Verdict::Ok
    );
    assert_eq!(
        judge(&change(
            "crates/fuxx/src/a.rs",
            renamed("src/a.rs"),
            Some(1200),
            1251
        )),
        Verdict::Fail("crates/fuxx/src/a.rs: grew by 51 lines (existing file, cap +50)".into())
    );
}

#[test]
fn renamed_file_shrinking_is_ok() {
    assert_eq!(
        judge(&change(
            "crates/fuxx/src/a/mod.rs",
            renamed("src/a.rs"),
            Some(5000),
            300
        )),
        Verdict::Ok
    );
}

#[test]
fn is_test_file_knows_the_three_shapes() {
    assert!(is_test_file(Path::new("x/tests.rs")));
    assert!(is_test_file(Path::new("x/agent_idle_tests.rs")));
    assert!(is_test_file(Path::new("x/tests/fixtures.rs")));
    assert!(!is_test_file(Path::new("x/contests.rs")));
    assert!(!is_test_file(Path::new("x/tests_helper.rs")));
}

#[test]
fn name_status_lines_become_changes() {
    let parsed = parse_name_status(
        "M\tsrc/a.rs\nA\tsrc/b.rs\nR100\tsrc/c.rs\tcrates/fuxx/src/c.rs\nD\tsrc/d.rs\nM\tREADME.md\n",
    );
    assert_eq!(
        parsed,
        vec![
            (PathBuf::from("src/a.rs"), Status::Modified),
            (PathBuf::from("src/b.rs"), Status::Added),
            (
                PathBuf::from("crates/fuxx/src/c.rs"),
                Status::Renamed(PathBuf::from("src/c.rs"))
            ),
            (PathBuf::from("src/d.rs"), Status::Deleted),
        ]
    );
}

#[test]
fn a_moved_file_below_the_rename_threshold_pairs_with_its_old_path() {
    // git sees a move that also lost most of its lines (tests moved out) as delete + add.
    let entries = vec![
        (PathBuf::from("crates/fuxx/src/a.rs"), Status::Added),
        (PathBuf::from("crates/fuxx/src/new.rs"), Status::Added),
        (PathBuf::from("src/a.rs"), Status::Deleted),
        (PathBuf::from("src/gone.rs"), Status::Deleted),
    ];
    assert_eq!(
        pair_moves(entries),
        vec![
            (
                PathBuf::from("crates/fuxx/src/a.rs"),
                Status::Renamed(PathBuf::from("src/a.rs"))
            ),
            (PathBuf::from("crates/fuxx/src/new.rs"), Status::Added),
        ]
    );
}
