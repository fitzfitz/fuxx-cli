use super::*;

/// Chore 49: a folded run of tool rows says what it holds: its calls, then its subagents.
#[test]
fn run_counts_name_the_calls_and_the_subagents() {
    assert_eq!(run_counts(2, 1), "2 actions · 1 subagent");
    assert_eq!(run_counts(1, 0), "1 action");
    assert_eq!(run_counts(0, 2), "2 subagents");
}
use crate::agent_steps::tests::{CWD, check, failed, passed, read, tool, touching};
use fuxx_agent::agent_activity::{Activity, CheckWhat, How, Outcome, ToolKind};
use fuxx_agent::providers::ToolDetail;
use std::path::Path;
use std::time::Duration;

#[test]
fn file_summaries() {
    let ch = |at, p, m| Touch {
        path: "src/api.rs".into(),
        how: How::Changed {
            plus: p,
            minus: m,
            at,
        },
    };
    let e = ToolKind::Edit;
    assert_eq!(
        file_summary(&[(&ch(Some(543), Some(1), Some(0)), false, e)]),
        "edited at :543 · +1 −0"
    );
    let r = |a, b| Touch {
        path: "src/api_client.rs".into(),
        how: How::Read {
            lines: Some((a, b)),
        },
    };
    let script = Touch {
        path: "src/api_client.rs".into(),
        how: How::ScriptTouched,
    };
    let x = ToolKind::Execute;
    assert_eq!(
        file_summary(&[
            (&r(80, 400), false, ToolKind::Read),
            (&r(78, 120), false, ToolKind::Read),
            (&script, false, x),
            (&script, false, x),
        ]),
        "read 80–400, 78–120 · script 2×"
    );
    assert_eq!(file_summary(&[(&script, false, x)]), "touched by a script");
    let searched = Touch {
        path: "src/help_commands.rs".into(),
        how: How::Searched { matches: Some(3) },
    };
    assert_eq!(
        file_summary(&[(&searched, false, ToolKind::Search)]),
        "searched · 3 matches"
    );
    assert_eq!(
        file_summary(&[(&ch(None, Some(1), Some(1)), true, e)]),
        "edit failed"
    );
    assert_eq!(
        file_summary(&[(&ch(None, None, None), false, ToolKind::Delete)]),
        "deleted"
    );
}

/// A change that took more than one try says so in words (the 2026-11-24 chores).
#[test]
fn a_failed_edit_says_first_try_failed() {
    let ch = |at, p, m| Touch {
        path: "src/api.rs".into(),
        how: How::Changed {
            plus: p,
            minus: m,
            at,
        },
    };
    let e = ToolKind::Edit;
    let missed = ch(None, Some(1), Some(1));
    let made = ch(None, Some(4), Some(2));
    assert_eq!(
        file_summary(&[(&missed, true, e), (&made, false, e)]),
        "edited · +4 −2 · 1st try failed"
    );
    assert_eq!(
        file_summary(&[(&missed, true, e), (&missed, true, e), (&made, false, e)]),
        "edited · +4 −2 · 2 tries failed"
    );
}

#[test]
fn checks_summaries_say_each_scopes_latest_state() {
    let cwd = Path::new(CWD);
    let cli = |o| check(CheckWhat::Tests, "cargo test cli::", o);
    let api = |o| check(CheckWhat::Tests, "cargo test api::", o);
    let planned = |o| Activity {
        planned_failure: true,
        ..cli(o)
    };
    let e0425 = Outcome::Failed {
        failed: None,
        of: None,
        first_error: Some("error[E0425]: cannot find function `call_within`".into()),
    };
    let build = |o| check(CheckWhat::Build, "cargo build", o);
    let lint = |o| check(CheckWhat::Lint, "cargo clippy", o);
    let s = |runs: &[Activity]| checks_summary(&runs.iter().collect::<Vec<_>>(), cwd);
    assert_eq!(s(&[cli(passed(2))]), "tests · 2 passed");
    assert_eq!(s(&[cli(passed(2)), build(passed_any())]), "2 passing");
    // Spelled out (the 2026-11-24 chores: "I don't understand the state at all").
    assert_eq!(
        s(&[planned(failed(1, 3))]),
        "tests · expected — test written first"
    );
    assert_eq!(
        s(&[planned(failed(1, 3)), cli(passed(2))]),
        "tests · red → green · 2 passed"
    );
    assert_eq!(
        s(&[cli(failed(1, 3)), cli(passed(3))]),
        "tests · 3 passed · fixed"
    );
    // A scope still failing names its kind and filter, whatever passed since.
    assert_eq!(
        s(&[cli(failed(1, 3)), api(passed(2))]),
        "tests failed · cli:: 1 of 3"
    );
    assert_eq!(
        s(&[cli(failed(1, 3)), cli(failed(1, 3))]),
        "tests failed · cli:: 1 of 3"
    );
    assert_eq!(s(&[build(e0425.clone())]), "build failed · E0425");
    assert_eq!(
        s(&[cli(e0425)]),
        "build failed · E0425",
        "a compile error under cargo test is the build's"
    );
    assert_eq!(s(&[cli(Outcome::Unknown)]), "tests · ran");
    assert_eq!(
        s(&[
            cli(failed(1, 3)),
            api(failed(2, 4)),
            lint(passed_any()),
            cli(passed(3)),
            api(passed(4)),
        ]),
        "3 passing · 2 fixed"
    );
}

fn passed_any() -> Outcome {
    Outcome::Passed { n: None }
}

#[test]
fn a_failed_calls_chip_is_its_first_error_and_a_compile_error_is_the_builds() {
    let bad = |e: &str| Activity {
        failed: Some(e.into()),
        ..Default::default()
    };
    assert_eq!(
        outcome_phrase(&bad("String to replace not found in file.")).as_deref(),
        Some("String to replace not found in file.")
    );
    let long = outcome_phrase(&bad(&"x".repeat(80))).unwrap();
    assert_eq!(long.chars().count(), 40);
    assert!(long.ends_with('…'));
    assert_eq!(outcome_phrase(&bad("  ")).as_deref(), Some("failed"));
    assert_eq!(
        outcome_phrase(&check(CheckWhat::Tests, "cargo test", failed(1, 3))).as_deref(),
        Some("1 of 3 failed"),
        "the row's title already says what ran"
    );
    let e0425 = Outcome::Failed {
        failed: None,
        of: None,
        first_error: Some("error[E0425]: cannot find function `call_within`".into()),
    };
    assert_eq!(
        outcome_phrase(&check(CheckWhat::Tests, "cargo test", e0425)).as_deref(),
        Some("build failed · E0425"),
        "the tests never ran"
    );
}

#[test]
fn a_failed_or_denied_calls_title_is_the_plain_verb() {
    let mut a = Activity {
        derived: "Edited cli.rs".into(),
        failed: Some("String to replace not found in file.".into()),
        ..Default::default()
    };
    assert_eq!(a.title(), "Edit cli.rs");
    a.derived = "Listed files".into();
    assert_eq!(a.title(), "List files");
    a.said = Some("Fix the import".into());
    assert_eq!(a.title(), "Fix the import", "the agent's words stay");
    let denied = Activity {
        derived: "Ran tests".into(),
        not_run: true,
        ..Default::default()
    };
    assert_eq!(denied.title(), "Run tests");
}

#[test]
fn an_unknown_check_never_marks_its_row_green() {
    let unknown = check(CheckWhat::Tests, "cargo test", Outcome::Unknown);
    assert_eq!(row_mark(false, Some(true), &unknown), RowMark::Unknown);
    let ok = check(CheckWhat::Tests, "cargo test", passed(2));
    assert_eq!(row_mark(false, Some(true), &ok), RowMark::Ok);
    let planned = Activity {
        planned_failure: true,
        ..check(CheckWhat::Tests, "cargo test", failed(1, 3))
    };
    assert_eq!(row_mark(false, Some(false), &planned), RowMark::Planned);
    assert_eq!(row_mark(true, None, &ok), RowMark::Running);
}

#[test]
fn row_words_lead_with_the_description_and_trace_the_command() {
    let mut tests = tool(
        "1",
        Activity {
            said: Some("Run the CLI tests".into()),
            ..check(CheckWhat::Tests, "cargo test --bin fuxx cli::", passed(2))
        },
    );
    if let Item::Tool { detail, .. } = &mut tests {
        *detail = Some(ToolDetail::Command("cargo test --bin fuxx cli::".into()));
    }
    assert_eq!(
        row_words(&tests),
        RowWords {
            title: "Run the CLI tests".into(),
            trace: Some("cargo test --bin fuxx cli::".into()),
            chips: vec!["2 passed".into()],
        }
    );
    let write = tool(
        "2",
        touching(
            ToolKind::Edit,
            "/tmp/fx/code/my-app/src/link_route.rs",
            How::Changed {
                plus: Some(41),
                minus: Some(0),
                at: None,
            },
        ),
    );
    assert_eq!(
        row_words(&write),
        RowWords {
            title: "Edited link_route.rs".into(),
            trace: None,
            chips: vec!["+41 −0".into()],
        }
    );
    let e0425 = Outcome::Failed {
        failed: None,
        of: None,
        first_error: Some("error[E0425]: cannot find function `call_within`".into()),
    };
    let build = tool("3", check(CheckWhat::Build, "cargo build", e0425));
    assert_eq!(row_words(&build).chips, ["build failed · E0425"]);
    let mut running = tool("4", check(CheckWhat::Tests, "cargo test", Outcome::Unknown));
    if let Item::Tool { running: r, ok, .. } = &mut running {
        *r = true;
        *ok = None;
    }
    assert_eq!(row_words(&running).title, "Running tests");
    assert!(row_words(&running).chips.is_empty());
    // A whole-file read says how many lines it read, as the row did before.
    let mut whole = read("5", "src/api.rs");
    if let Item::Tool { output, .. } = &mut whole {
        *output = Some("a\nb\nc".into());
    }
    assert_eq!(row_words(&whole).chips, ["3 lines"]);
}

#[test]
fn a_column_s_tip_is_its_row_outcome_and_time() {
    let a = check(CheckWhat::Tests, "cargo test cli::", passed(2));
    assert_eq!(
        column_tip(&a, Some(Duration::from_secs(9))),
        "Ran tests cli:: · 2 passed · 9s"
    );
    assert_eq!(column_tip(&a, None), "Ran tests cli:: · 2 passed");
}

#[test]
fn header_counts_failed_calls_and_time_when_known() {
    assert_eq!(
        header(&counts(8, 5), Some(Duration::from_secs(112))),
        "8 actions · 5 files · 1m 52s"
    );
    assert_eq!(header(&counts(8, 5), None), "8 actions · 5 files");
    assert_eq!(
        header(&counts(8, 5), Some(Duration::from_millis(600))),
        "8 actions · 5 files",
        "no time under a second"
    );
    assert_eq!(counts(1, 1), "1 action · 1 file");
}

#[test]
fn a_long_command_s_trace_is_capped() {
    let cmd = format!("python3 -c '{}'", "x = 1; ".repeat(400));
    let mut item = tool("1", Activity::default());
    if let Item::Tool { detail, .. } = &mut item {
        *detail = Some(ToolDetail::Command(cmd));
    }
    let trace = row_words(&item).trace.expect("a trace");
    assert_eq!(trace.chars().count(), TRACE_MAX);
    assert!(trace.ends_with('…'));
}
