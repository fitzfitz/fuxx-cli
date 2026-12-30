use super::*;
use crate::worktrees::repo_tests::Repo;

#[test]
fn spaces_become_dashes() {
    assert_eq!(tidy(" my  new branch "), "my-new-branch");
    assert_eq!(tidy("fix/a\tb"), "fix/a-b");
    assert_eq!(tidy("   "), "");
}

#[test]
fn a_name_that_clashes_says_with_what() {
    let Some(repo) = Repo::new("branch-name") else {
        return println!("skipped: no git");
    };
    let bad = |name: &str, there: &[&str]| {
        let there: Vec<String> = there.iter().map(|b| b.to_string()).collect();
        bad_branch(&repo.git, &repo.root, name, &there)
    };
    assert_eq!(bad("", &[]), Some(BadName::Empty));
    for refused in ["-x", "HEAD", "a..b", "x.lock", ".hid", "@", "a b"] {
        assert_eq!(bad(refused, &[]), Some(BadName::Refused), "{refused}");
    }
    assert_eq!(bad("feat", &["feat"]), Some(BadName::Branch));
    assert_eq!(bad("Feat", &["feat"]), Some(BadName::Branch));
    assert_eq!(
        bad("feat", &["feat/x"]),
        Some(BadName::Beside("feat/x".into()))
    );
    assert_eq!(
        bad("feat/x", &["feat"]),
        Some(BadName::Beside("feat".into()))
    );
    assert_eq!(bad("feature", &["feat"]), None);
}

/// What needs no git is told without it.
#[test]
fn a_clash_is_told_from_the_names_alone() {
    let there = ["feat/x".to_string(), "Fix".to_string()];
    assert_eq!(clash("", &there), Some(BadName::Empty));
    assert_eq!(clash("fix", &there), Some(BadName::Branch));
    assert_eq!(
        clash("feat", &there),
        Some(BadName::Beside("feat/x".into()))
    );
    assert_eq!(clash("a..b", &there), None, "git's to say");
}
