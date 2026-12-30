use fuxx_git::branch_list::Target;

use super::*;

fn words(ask: &Ask) -> Vec<String> {
    ask.facts.iter().map(Fact::words).collect()
}

#[test]
fn the_question_warns_or_shows_a_typed_branchs_conflict() {
    let claude = vec!["Claude Code".to_string()];
    let local = || Target::Local("feature/rows".into());
    // Counted clean, 2 dirty files: both come along; Switch can be pressed.
    let ask = question(local(), Some(0), &claude, 2, 0);
    assert_eq!(
        words(&ask),
        [
            "Claude Code is running in this folder",
            "2 uncommitted files come along"
        ]
    );
    assert!(ask.can_switch);
    // Unknown count: every dirty file is said to come along (git decides).
    assert_eq!(
        words(&question(local(), None, &[], 3, 0)),
        ["3 uncommitted files come along"]
    );
    // A clean tree and nothing running: still asked.
    let ask = question(local(), Some(0), &[], 0, 0);
    assert!(ask.facts.is_empty() && ask.can_switch);
    // A typed branch that would conflict: its count in place of the warnings, no Switch.
    let ask = question(Target::Origin("fix".into()), Some(2), &claude, 5, 1);
    assert_eq!(words(&ask), ["2 files in the way"]);
    assert!(!ask.can_switch);
    assert_eq!(ask.target, Target::Origin("fix".into()));
}

#[test]
fn the_question_warns_of_commits_on_no_branch() {
    let ask = question(Target::Local("main".into()), Some(0), &[], 1, 2);
    assert_eq!(
        words(&ask),
        [
            "1 uncommitted file comes along",
            "2 commits are on no branch: after switching only the reflog has them"
        ]
    );
    assert!(ask.can_switch);
    let one = question(Target::Local("main".into()), Some(0), &[], 0, 1);
    assert_eq!(
        words(&one),
        ["1 commit is on no branch: after switching only the reflog has it"]
    );
}

#[test]
fn what_runs_here_by_name_or_by_number() {
    let runs = |who: &[&str]| {
        let who: Vec<String> = who.iter().map(|w| w.to_string()).collect();
        words(&question(Target::Local("x".into()), Some(0), &who, 0, 0))
    };
    assert_eq!(runs(&["vite"]), ["vite is running in this folder"]);
    assert_eq!(
        runs(&["vite", "Claude", "vite"]),
        ["3 programs are running in this folder"]
    );
}
