use fuxx_git::branch_list::Target;

use super::*;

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
