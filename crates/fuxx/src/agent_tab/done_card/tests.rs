use super::*;

fn head(files: usize, plus: u32, minus: u32, checks: Option<&str>) -> String {
    Head {
        took: Some(std::time::Duration::from_secs(542)),
        files,
        plus,
        minus,
        checks: checks.map(str::to_string),
    }
    .joined()
}

/// Your picture's header: how long, how many files and their +/−, then the checks.
#[test]
fn the_head_says_done_files_and_checks() {
    assert_eq!(
        head(2, 41, 7, Some("checks passed")),
        "Done · 9m 2s · 2 files changed +41 \u{2212}7 · checks passed"
    );
    assert_eq!(head(1, 3, 0, None), "Done · 9m 2s · 1 file changed +3");
    assert_eq!(head(0, 0, 0, None), "Done · 9m 2s", "nothing changed");
}

/// The checks' words from the status row's chip: passed, ran, or what still fails.
#[test]
fn the_checks_words_follow_the_chip() {
    use crate::agent_status_line::{Chip, ChipKind, ChipState};
    let chip = |state, text: &str| Chip {
        kind: ChipKind::Checks,
        state,
        text: text.into(),
    };
    assert_eq!(
        checks_words(&chip(ChipState::Passed, "checks")),
        "checks passed"
    );
    assert_eq!(checks_words(&chip(ChipState::Ran, "checks")), "checks ran");
    assert_eq!(
        checks_words(&chip(ChipState::Failed, "tests")),
        "tests failing"
    );
}

/// The fold motion chore: the opened list is its rows and its padding, nothing when no file changed.
#[test]
fn the_list_is_its_rows_and_padding() {
    assert_eq!((CARD_ROW, LIST_Y), (22.0, 4.0));
    assert_eq!(list_height(3), 74.0);
    assert_eq!(list_height(1), 30.0);
    assert_eq!(list_height(0), 0.0);
}
