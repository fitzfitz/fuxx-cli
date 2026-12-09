use super::*;

const CARGO_TEST_FAILED_TAIL: &str = include_str!("fixtures/checks/cargo-test-failed-tail.txt");

#[test]
fn a_search_with_no_match_is_not_a_failure() {
    let r = read_command("rg -n NOPE src/api.rs");
    let start = Activity {
        kind: r.kind,
        derived: r.derived,
        touches: r.touches,
        ..Default::default()
    };
    let a = finished(
        start,
        Finish {
            ok: false,
            exit: Some(1),
            output: "",
            error: None,
            not_run: false,
            exit_hidden: false,
        },
    );
    assert_eq!(a.failed, None);
    assert_eq!(a.touches[0].how, How::Searched { matches: Some(0) });
}

#[test]
fn the_agents_words_lead_the_title() {
    let mut a = Activity {
        derived: "Ran tests cli::".into(),
        said: Some("Run the CLI tests".into()),
        ..Default::default()
    };
    assert_eq!(a.title(), "Run the CLI tests");
    a.said = None;
    assert_eq!(a.title(), "Ran tests cli::");
}

/// Chore 2026-12-08: a title is one line. Claude's adapter titles a Bash call with its whole
/// command, a heredoc's lines and all; a row drew each line, spilling over the rows below.
#[test]
fn a_title_is_one_line() {
    let heredoc = "python3 - <<'EOF'\np='src/right_sidebar.rs'\n\ts=open(p).read()\nEOF";
    let flat = "python3 - <<'EOF' p='src/right_sidebar.rs' s=open(p).read() EOF";
    let mut a = Activity {
        kind: ToolKind::Execute,
        derived: heredoc.into(),
        ..Default::default()
    };
    assert_eq!(a.title(), flat);
    assert_eq!(a.running_title(), flat);
    a.said = Some("Fix the\nimport".into());
    assert_eq!(a.title(), "Fix the import");
    assert_eq!(a.running_title(), "Fix the import");
    // One line already: borrowed as it is.
    a.said = Some("Run the tests".into());
    assert!(matches!(a.title(), Cow::Borrowed("Run the tests")));
}

#[test]
fn derived_words_say_verb_and_object() {
    let t = |p: &str, how| {
        vec![Touch {
            path: p.into(),
            how,
        }]
    };
    assert_eq!(
        derived_words(
            ToolKind::Read,
            &t(
                "/tmp/fx/code/my-app/src/api_client.rs",
                How::Read {
                    lines: Some((80, 400))
                }
            ),
            None,
            ""
        ),
        "Read api_client.rs 80–400"
    );
    assert_eq!(
        derived_words(
            ToolKind::Edit,
            &t(
                "src/api.rs",
                How::Changed {
                    plus: None,
                    minus: None,
                    at: Some(543)
                }
            ),
            None,
            ""
        ),
        "Edited api.rs:543"
    );
    let tests = Check {
        what: CheckWhat::Tests,
        scope: "cargo test --bin fuxx cli::".into(),
        outcome: Outcome::Unknown,
    };
    assert_eq!(
        derived_words(ToolKind::Execute, &[], Some(&tests), ""),
        "Ran tests cli::"
    );
    let two = [
        Touch {
            path: "src/a.rs".into(),
            how: How::Searched { matches: None },
        },
        Touch {
            path: "src/b.rs".into(),
            how: How::Searched { matches: None },
        },
    ];
    assert_eq!(
        derived_words(ToolKind::Search, &two, None, "METHODS"),
        "Searched 2 files for METHODS"
    );
    assert_eq!(
        derived_words(ToolKind::Fetch, &[], None, "https://docs.rs/gpui"),
        "Fetched docs.rs"
    );
}

#[test]
fn running_titles_use_the_present() {
    let tests = Check {
        what: CheckWhat::Tests,
        scope: "cargo test".into(),
        outcome: Outcome::Unknown,
    };
    assert_eq!(
        Activity {
            kind: ToolKind::Execute,
            check: Some(tests),
            ..Default::default()
        }
        .running_title(),
        "Running tests"
    );
    let read = vec![Touch {
        path: "src/api.rs".into(),
        how: How::Read { lines: None },
    }];
    assert_eq!(
        Activity {
            kind: ToolKind::Read,
            touches: read,
            ..Default::default()
        }
        .running_title(),
        "Reading api.rs"
    );
}

#[test]
fn a_failed_call_changes_nothing() {
    let edit = vec![Touch {
        path: "src/api.rs".into(),
        how: How::Changed {
            plus: Some(1),
            minus: Some(0),
            at: None,
        },
    }];
    let mut a = Activity {
        kind: ToolKind::Edit,
        touches: edit,
        ..Default::default()
    };
    assert_eq!(a.changed().count(), 1);
    a.failed = Some("String to replace not found in file.".into());
    assert_eq!(a.changed().count(), 0);
    assert!(a.real_failure());
    a.not_run = true;
    assert!(!a.real_failure());
}

#[test]
fn failure_announcements_are_read_from_the_agents_words() {
    for yes in [
        "Write the failing test first (red first).",
        "Run it (red)",
        "Run the failing test first",
        "This should fail",
        "I expect the new test to fail",
        "TDD: red, then green",
        "Write the test first, TDD style, so it fails",
    ] {
        assert!(announces_failure(yes), "{yes}");
    }
    for no in [
        "Run the tests",
        "Fix the failing build",
        "Expected output",
        "Read the red theme",
        "Nothing should fail now",
        "None of these should fail.",
        "This should not fail; it's a refactor",
        "I don't expect it to fail",
        "It won't fail this time, I fixed the import",
        "TDD: add the test",
        "The repo follows TDD. Run the suite.",
    ] {
        assert!(!announces_failure(no), "{no}");
    }
}

#[test]
fn finishing_reads_a_check_s_outcome_and_a_plain_command_s_exit() {
    let check = Check {
        what: CheckWhat::Tests,
        scope: "cargo test".into(),
        outcome: Outcome::Unknown,
    };
    let start = Activity {
        kind: ToolKind::Execute,
        check: Some(check),
        ..Default::default()
    };
    let done = finished(
        start,
        Finish {
            ok: true,
            exit: None,
            output: CARGO_TEST_FAILED_TAIL,
            error: None,
            not_run: false,
            exit_hidden: true,
        },
    );
    assert!(done.check_failed() && done.failed.is_none());
    let plain = Activity {
        kind: ToolKind::Execute,
        derived: "Ran ls".into(),
        ..Default::default()
    };
    let done = finished(
        plain,
        Finish {
            ok: false,
            exit: Some(2),
            output: "ls: nope: No such file or directory",
            error: None,
            not_run: false,
            exit_hidden: false,
        },
    );
    assert_eq!(
        (done.failed.as_deref(), done.exit),
        (Some("ls: nope: No such file or directory"), Some(2))
    );
}

#[test]
fn a_provider_that_sends_none_gets_a_fallback() {
    let diff = ToolDetail::Diff {
        path: "/tmp/fx/code/my-app/src/api.rs".into(),
        unified: "@@ -1,1 +1,2 @@\n-a\n+b\n+c\n".into(),
    };
    let a = fallback("Edit", "api.rs", Some(&diff), Some(true), None);
    assert_eq!(a.kind, ToolKind::Edit);
    assert_eq!(a.changed().count(), 1);
    let cmd = ToolDetail::Command("cargo test".into());
    assert_eq!(
        fallback(
            "Bash",
            "cargo test",
            Some(&cmd),
            Some(true),
            Some("test result: ok. 2 passed; 0 failed")
        )
        .check
        .map(|c| c.outcome),
        Some(Outcome::Passed { n: Some(2) })
    );
}
