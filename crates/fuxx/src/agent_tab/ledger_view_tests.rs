use super::*;
use fuxx_agent::agent_activity::{CheckWhat, Outcome};

fn scope(runs: &[(Outcome, bool)]) -> Scope {
    Scope {
        what: CheckWhat::Tests,
        scope: "cargo test".into(),
        runs: runs.to_vec(),
    }
}

/// Chore 36, your picture's rows: one mark per row, the latest run's; no "ran" beside an
/// empty circle.
#[test]
fn a_checks_row_shows_its_latest_run() {
    let failed = Outcome::Failed {
        failed: Some(1),
        of: Some(3),
        first_error: None,
    };
    let passed = Outcome::Passed { n: Some(1) };
    assert_eq!(
        check_row(&scope(&[(Outcome::Unknown, false)])),
        (Mark::NoVerdict, "ran".to_string())
    );
    assert_eq!(
        check_row(&scope(&[
            (Outcome::Unknown, false),
            (Outcome::Unknown, false)
        ])),
        (Mark::NoVerdict, "ran".to_string())
    );
    assert_eq!(
        check_row(&scope(&[(failed.clone(), false), (passed, false)])),
        (Mark::Done, "1 passed".to_string())
    );
    assert_eq!(
        check_row(&scope(&[(failed.clone(), false)])),
        (Mark::Failed, "1 of 3 failed".to_string())
    );
    let (mark, words) = check_row(&scope(&[(failed, true)]));
    assert_eq!(mark, Mark::Stopped, "a planned failure: a dim ✕, never red");
    assert_eq!(words, crate::agent_step_words::PLANNED);
}
