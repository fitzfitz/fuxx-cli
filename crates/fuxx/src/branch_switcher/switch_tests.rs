use fuxx_git::branch_list::Target;

use super::*;

fn there(name: &str) -> Subject {
    Subject::There(Target::Local(name.into()))
}

fn words(ask: &Ask) -> Vec<String> {
    ask.facts.iter().map(Fact::words).collect()
}

#[test]
fn the_question_warns_of_what_runs_and_what_comes_along() {
    let claude = vec!["Claude Code".to_string()];
    let ask = question(there("feature/rows"), &claude, 2, 0);
    assert_eq!(
        words(&ask),
        [
            "Claude Code is running in this folder",
            "2 uncommitted files come along"
        ]
    );
    // A clean tree and nothing running: still asked.
    assert!(question(there("feature/rows"), &[], 0, 0).facts.is_empty());
}

#[test]
fn a_new_branch_says_where_it_starts_and_keeps_your_commits() {
    let new = |from| Subject::New {
        name: "fix".into(),
        from,
    };
    let main = Stem::Main(Target::Local("main".into()));
    let here = Stem::Here {
        name: "abc1234".into(),
        full: "abc1234".into(),
    };
    assert_eq!(
        words(&question(new(main), &[], 0, 1)),
        [
            "A new branch, from main",
            "1 commit is on no branch: after switching only the reflog has it"
        ]
    );
    let kept = question(new(here), &[], 0, 1);
    assert_eq!(words(&kept), ["A new branch, from abc1234"]);
}

#[test]
fn the_question_warns_of_commits_on_no_branch() {
    let ask = question(there("main"), &[], 1, 2);
    assert_eq!(
        words(&ask),
        [
            "1 uncommitted file comes along",
            "2 commits are on no branch: after switching only the reflog has them"
        ]
    );
    let one = question(there("main"), &[], 0, 1);
    assert_eq!(
        words(&one),
        ["1 commit is on no branch: after switching only the reflog has it"]
    );
}

#[test]
fn what_runs_here_by_name_or_by_number() {
    let runs = |who: &[&str]| {
        let who: Vec<String> = who.iter().map(|w| w.to_string()).collect();
        words(&question(there("x"), &who, 0, 0))
    };
    assert_eq!(runs(&["vite"]), ["vite is running in this folder"]);
    assert_eq!(
        runs(&["vite", "Claude", "vite"]),
        ["3 programs are running in this folder"]
    );
}
