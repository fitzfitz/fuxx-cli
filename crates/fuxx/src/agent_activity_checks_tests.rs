use super::*;

const CARGO_TEST_FAILED: &str = include_str!("fixtures/checks/cargo-test-failed.txt");
const CARGO_TEST_FAILED_TAIL: &str = include_str!("fixtures/checks/cargo-test-failed-tail.txt");
const CARGO_TEST_OK: &str = include_str!("fixtures/checks/cargo-test-ok.txt");
const CARGO_BUILD_E0425: &str = include_str!("fixtures/checks/cargo-build-e0425.txt");
const PYTEST_FAILED: &str = include_str!("fixtures/checks/pytest-failed.txt");
const JEST_FAILED: &str = include_str!("fixtures/checks/jest-failed.txt");
const VITEST_FAILED: &str = include_str!("fixtures/checks/vitest-failed.txt");
const GO_TEST_FAILED: &str = include_str!("fixtures/checks/go-test-failed.txt");

#[test]
fn cargo_test_failures_sum_across_binaries() {
    assert_eq!(
        cargo(CARGO_TEST_FAILED),
        Some(Outcome::Failed {
            failed: Some(1),
            of: Some(3),
            first_error: Some(
                "cli::tests::bad: assertion `left == right` failed (src/cli.rs:42)".into()
            ),
        })
    );
}

#[test]
fn cargo_test_passes_count_every_result_line() {
    assert_eq!(cargo(CARGO_TEST_OK), Some(Outcome::Passed { n: Some(14) }));
}

#[test]
fn a_compile_error_fails_with_its_first_error_and_code() {
    let first = "error[E0425]: cannot find function `call_within` in this scope";
    assert_eq!(
        cargo(CARGO_BUILD_E0425),
        Some(Outcome::Failed {
            failed: None,
            of: None,
            first_error: Some(first.into())
        })
    );
    assert_eq!(error_code(first), Some("E0425"));
}

#[test]
fn pytest_jest_vitest_and_go_summaries() {
    assert!(
        matches!(pytest(PYTEST_FAILED), Some(Outcome::Failed { failed: Some(1), of: Some(6), first_error: Some(e) }) if e == "FAILED tests/test_api.py::test_get - assert 1 == 2")
    );
    assert_eq!(
        pytest("==== 6 passed in 0.10s ===="),
        Some(Outcome::Passed { n: Some(6) })
    );
    assert!(
        matches!(jest(JEST_FAILED), Some(Outcome::Failed { failed: Some(1), of: Some(5), first_error: Some(e) }) if e == "● api › returns the user")
    );
    assert!(matches!(
        jest(VITEST_FAILED),
        Some(Outcome::Failed {
            failed: Some(1),
            of: Some(5),
            ..
        })
    ));
    assert!(
        matches!(go_test(GO_TEST_FAILED), Some(Outcome::Failed { failed: Some(1), of: None, first_error: Some(e) }) if e == "--- FAIL: TestGet (0.00s)")
    );
    assert_eq!(
        go_test("ok  \tcode/my-app/api\t0.01s\n"),
        Some(Outcome::Passed { n: None })
    );
}

#[test]
fn the_output_wins_over_an_exit_code_a_pipe_hid() {
    assert!(matches!(
        outcome(CheckWhat::Tests, CARGO_TEST_FAILED_TAIL, None, true, true),
        Outcome::Failed {
            failed: Some(1),
            of: Some(3),
            ..
        }
    ));
}

#[test]
fn a_piped_check_with_no_summary_is_unknown_never_passed() {
    assert_eq!(
        outcome(
            CheckWhat::Tests,
            "   Compiling fuxx v0.13.0\n",
            None,
            true,
            true
        ),
        Outcome::Unknown
    );
    assert_eq!(
        outcome(CheckWhat::Lint, "", Some(0), true, false),
        Outcome::Passed { n: None }
    );
    assert_eq!(
        outcome(
            CheckWhat::Lint,
            "Diff in /tmp/fx/code/my-app/src/api.rs at line 3:\n",
            Some(1),
            false,
            false
        ),
        Outcome::Failed {
            failed: None,
            of: None,
            first_error: Some("Diff in /tmp/fx/code/my-app/src/api.rs at line 3:".into())
        }
    );
}

#[test]
fn an_exit_another_command_decides_is_ignored() {
    use crate::agent_activity_command::read_command;
    // `; echo done`: Claude says ok and no exit; no summary → Unknown, never green.
    let hidden = !read_command("cargo fmt --check; echo done").exit_trusted;
    assert_eq!(
        outcome(CheckWhat::Lint, "", None, true, hidden),
        Outcome::Unknown
    );
    // agy always reports an exit: a piped check's 0 is the pipe's.
    assert_eq!(
        outcome(
            CheckWhat::Tests,
            "   Compiling fuxx v0.13.0\n",
            Some(0),
            true,
            true
        ),
        Outcome::Unknown
    );
}

#[test]
fn a_failing_exit_beats_a_passing_summary() {
    // cargo: every result line ok, but a binary crashed.
    let crashed = "Exit code 101\nrunning 12 tests\ntest result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n     Running tests/integration.rs\nerror: test failed, to rerun pass `--test integration`\n\nCaused by:\n  process didn't exit successfully: `target/debug/deps/integration-1a2b` (signal: 11, SIGSEGV: invalid memory reference)\n";
    assert!(matches!(
        cargo(crashed),
        Some(Outcome::Failed { first_error: Some(e), .. }) if e.contains("SIGSEGV")
    ));
    // A trusted non-zero exit turns any passing summary red.
    assert!(matches!(
        outcome(
            CheckWhat::Tests,
            "==== 6 passed in 0.10s ====\nERROR: coverage under 80%\n",
            Some(2),
            false,
            false
        ),
        Outcome::Failed { .. }
    ));
    // Behind a pipe the exit isn't the check's: the summary stands.
    assert_eq!(
        outcome(
            CheckWhat::Tests,
            "==== 6 passed in 0.10s ====",
            Some(1),
            true,
            true
        ),
        Outcome::Passed { n: Some(6) }
    );
}

#[test]
fn a_failed_suite_fails_jest_and_vitest_even_when_every_test_passed() {
    assert!(matches!(
        jest("Test Suites: 1 failed, 2 passed, 3 total\nTests:       5 passed, 5 total\n"),
        Some(Outcome::Failed {
            failed: Some(1),
            of: Some(3),
            ..
        })
    ));
    assert!(matches!(
        jest(" Test Files  1 failed | 2 passed (3)\n      Tests  5 passed (5)\n"),
        Some(Outcome::Failed {
            failed: Some(1),
            of: Some(3),
            ..
        })
    ));
}

#[test]
fn ansi_colours_are_ignored() {
    assert!(matches!(
        pytest("\u{1b}[31m==== 1 failed, 5 passed in 0.12s ====\u{1b}[0m"),
        Some(Outcome::Failed {
            failed: Some(1),
            of: Some(6),
            ..
        })
    ));
}
