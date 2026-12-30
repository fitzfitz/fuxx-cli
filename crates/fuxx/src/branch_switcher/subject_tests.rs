use fuxx_git::branch_list::{LocalRef, Track};

use super::*;

fn local(name: &str) -> LocalRef {
    LocalRef {
        name: name.into(),
        upstream: None,
        track: Track::None,
        date: 0,
        subject: String::new(),
        commit: "c1".into(),
        worktree: None,
        linked: false,
    }
}

fn base(refs: &[&str]) -> Base {
    Base {
        name: "main".into(),
        refs: refs.iter().map(|r| r.to_string()).collect(),
    }
}

/// Each stem's name and the ref git is given.
fn told(head: Head, base: Option<&Base>) -> Vec<(String, String)> {
    let all = stems(&head, base);
    all.iter()
        .map(|s| (s.name().to_string(), s.full()))
        .collect()
}

fn pair(name: &str, full: &str) -> (String, String) {
    (name.into(), full.into())
}

#[test]
fn it_starts_on_main_or_on_your_branch() {
    let both = base(&["refs/remotes/origin/main", "refs/heads/main"]);
    let feat = || Head::Branch("feat".into());
    assert_eq!(
        told(feat(), Some(&both)),
        [
            pair("main", "refs/heads/main"),
            pair("feat", "refs/heads/feat")
        ]
    );
    // origin's only where there is none here.
    let origin = base(&["refs/remotes/origin/main"]);
    assert_eq!(
        told(feat(), Some(&origin))[0],
        pair("main", "refs/remotes/origin/main")
    );
    // Nothing to choose between.
    let on_main = told(Head::Branch("main".into()), Some(&both));
    assert_eq!(on_main, [pair("main", "refs/heads/main")]);
    assert_eq!(told(feat(), None), [pair("feat", "refs/heads/feat")]);
}

#[test]
fn detached_your_branch_is_that_commit_and_with_no_commit_there_is_none() {
    let both = base(&["refs/heads/main"]);
    let detached = told(Head::Detached("abc1234".into()), Some(&both));
    assert_eq!(detached[1], pair("abc1234", "abc1234"));
    assert!(told(Head::Unborn("main".into()), None).is_empty());
}

/// Only what a switch to it would write over is counted: from where you are nothing is.
#[test]
fn files_are_counted_at_main_and_not_where_you_are() {
    let both = base(&["refs/heads/main"]);
    let all = stems(&Head::Branch("feat".into()), Some(&both));
    let counts = |from: &Stem| {
        let new = Subject::New {
            name: "x".into(),
            from: from.clone(),
        };
        new.counts()
    };
    assert_eq!(counts(&all[0]), Some(Target::Local("main".into())));
    assert_eq!(counts(&all[1]), None);
    let there = Subject::There(Target::Origin("fix".into()));
    assert_eq!(there.counts(), Some(Target::Origin("fix".into())));
    assert_eq!(there.name(), "fix");
}

#[test]
fn it_stands_while_its_branch_does() {
    let rows = |local: &[LocalRef]| {
        let head = Head::Branch("main".into());
        fuxx_git::branch_list::rows(&head, local, &[], &Default::default(), &Default::default())
    };
    let (two, one) = (
        rows(&[local("main"), local("feat")]),
        rows(&[local("main")]),
    );
    let there = |name: &str| Subject::There(Target::Local(name.into()));
    assert!(there("feat").stands(&two) && !there("feat").stands(&one));
    assert!(!there("main").stands(&two), "you are on it");
    let new = Subject::New {
        name: "feat".into(),
        from: Stem::Here {
            name: "main".into(),
            full: "refs/heads/main".into(),
        },
    };
    assert!(new.stands(&one) && !new.stands(&two), "taken since");
}
