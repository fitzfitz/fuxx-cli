use super::*;
use crate::status::{Change, ChangeList, Counts, Mark};

fn at() -> Listed {
    Listed {
        path: "/r/a".into(),
        head: "1".repeat(40),
        branch: Some("a".into()),
        main: false,
        lock: None,
    }
}

fn detached() -> Listed {
    Listed {
        branch: None,
        ..at()
    }
}

fn base() -> Base {
    Base {
        name: "master".into(),
        refs: vec!["refs/heads/master".into()],
    }
}

fn holds(files: usize, ahead: u32, orphans: bool) -> Holds {
    Holds {
        changes: ChangeList {
            entries: (0..files)
                .map(|n| Change {
                    path: format!("f{n}").into(),
                    mark: Mark::Added,
                    counts: Counts::Unknown,
                    folder: false,
                    staged: false,
                    untracked: true,
                })
                .collect(),
            more: 0,
            counts_failed: false,
        },
        ahead: Some(ahead),
        commits: Vec::new(),
        orphans,
        paused: None,
        touched: None,
    }
}

fn told(at: &Listed, holds: Option<&Holds>, used: bool, lock: Lock) -> Verdict {
    judge(&Facts {
        at,
        holds,
        base: Some(&base()),
        used,
        lock,
        shared: false,
        inside: 0,
    })
}

#[test]
fn files_not_committed_block() {
    let v = told(&at(), Some(&holds(6, 0, false)), false, Lock::None);
    assert_eq!(v, Verdict::Blocked(Block::Files(6)));
    assert!(!v.nothing_to_lose());
}

#[test]
fn a_tab_or_a_live_lock_blocks() {
    let clean = holds(0, 0, false);
    assert_eq!(
        told(&at(), Some(&clean), true, Lock::None),
        Verdict::Blocked(Block::Used)
    );
    let locked = Listed {
        lock: Some("why".into()),
        ..at()
    };
    assert_eq!(
        told(&locked, Some(&clean), false, Lock::Live),
        Verdict::Blocked(Block::Locked("why".into()))
    );
}

#[test]
fn a_lock_nobody_reads_blocks() {
    let clean = holds(0, 0, false);
    assert_eq!(
        told(
            &at(),
            Some(&clean),
            false,
            Lock::Unknown("on a USB disk".into())
        ),
        Verdict::Blocked(Block::Locked("on a USB disk".into()))
    );
    // git says locked, the caller looked at no lock: it blocks too.
    let locked = Listed {
        lock: Some(String::new()),
        ..at()
    };
    assert_eq!(
        told(&locked, Some(&clean), false, Lock::None),
        Verdict::Blocked(Block::Locked(String::new()))
    );
}

#[test]
fn a_lock_left_behind_does_not_block() {
    let locked = Listed {
        lock: Some("claude session a (pid 7)".into()),
        ..at()
    };
    let v = told(&locked, Some(&holds(0, 0, false)), false, Lock::Gone);
    assert!(v.nothing_to_lose(), "{v:?}");
}

#[test]
fn a_detached_one_with_commits_of_its_own_blocks() {
    assert_eq!(
        told(&detached(), Some(&holds(0, 1, true)), false, Lock::None),
        Verdict::Blocked(Block::Orphans)
    );
    let v = told(&detached(), Some(&holds(0, 1, false)), false, Lock::None);
    assert!(matches!(
        v,
        Verdict::Goes {
            branch: Branch::None,
            ..
        }
    ));
    assert!(v.nothing_to_lose(), "a branch holds its commits");
}

#[test]
fn a_branch_with_its_own_commits_stays() {
    let v = told(&at(), Some(&holds(0, 4, false)), false, Lock::None);
    assert!(matches!(
        v,
        Verdict::Goes {
            branch: Branch::Stays(4),
            ..
        }
    ));
    assert!(!v.nothing_to_lose());
}

#[test]
fn a_merged_branch_goes() {
    let v = told(&at(), Some(&holds(0, 0, false)), false, Lock::None);
    assert!(matches!(
        v,
        Verdict::Goes {
            branch: Branch::Goes,
            ..
        }
    ));
    assert!(v.nothing_to_lose());
}

#[test]
fn the_default_branch_stays() {
    let on_base = Listed {
        branch: Some("master".into()),
        ..at()
    };
    let v = told(&on_base, Some(&holds(0, 0, false)), false, Lock::None);
    assert!(matches!(
        v,
        Verdict::Goes {
            branch: Branch::Kept,
            ..
        }
    ));
    assert!(v.nothing_to_lose());
}

#[test]
fn a_shared_branch_stays() {
    let v = judge(&Facts {
        at: &at(),
        holds: Some(&holds(0, 3, false)),
        base: Some(&base()),
        used: false,
        lock: Lock::None,
        shared: true,
        inside: 0,
    });
    assert!(matches!(
        v,
        Verdict::Goes {
            branch: Branch::Kept,
            ..
        }
    ));
    assert!(v.nothing_to_lose(), "the other worktree has its commits");
}

#[test]
fn no_default_branch_is_never_nothing_to_lose() {
    for at in [at(), detached()] {
        let mut held = holds(0, 0, false);
        held.ahead = None;
        let v = judge(&Facts {
            at: &at,
            holds: Some(&held),
            base: None,
            used: false,
            lock: Lock::None,
            shared: false,
            inside: 0,
        });
        assert!(
            matches!(
                v,
                Verdict::Goes {
                    branch: Branch::Kept | Branch::None,
                    ..
                }
            ),
            "{v:?}"
        );
        assert!(!v.nothing_to_lose());
    }
}

#[test]
fn what_cannot_be_read_blocks() {
    assert_eq!(
        told(&at(), None, false, Lock::None),
        Verdict::Blocked(Block::Unread)
    );
    // A Base, but no count against it: not known, so not "all of it is in there".
    let mut held = holds(0, 0, false);
    held.ahead = None;
    assert_eq!(
        told(&at(), Some(&held), false, Lock::None),
        Verdict::Blocked(Block::Unread)
    );
}

/// Main, Unread, Used, Locked, Files, Orphans: the first that applies is told.
#[test]
fn the_first_reason_is_told() {
    let bad = holds(2, 1, true);
    let locked = Listed {
        lock: Some("why".into()),
        ..detached()
    };
    let main = Listed {
        main: true,
        ..locked.clone()
    };
    let block = |at: &Listed, holds, used, lock| match told(at, holds, used, lock) {
        Verdict::Blocked(b) => b,
        v => panic!("{v:?}"),
    };
    assert_eq!(block(&main, None, true, Lock::Live), Block::Main);
    assert_eq!(block(&locked, None, true, Lock::Live), Block::Unread);
    assert_eq!(block(&locked, Some(&bad), true, Lock::Live), Block::Used);
    assert_eq!(
        block(&locked, Some(&bad), false, Lock::Live),
        Block::Locked("why".into())
    );
    assert_eq!(
        block(&locked, Some(&bad), false, Lock::Gone),
        Block::Files(2)
    );
    assert_eq!(
        block(&locked, Some(&holds(0, 1, true)), false, Lock::Gone),
        Block::Orphans
    );
}

#[test]
fn a_worktree_in_its_folder_is_counted() {
    let one = |path: &str| Listed {
        path: path.into(),
        ..at()
    };
    let all = [
        one("/r/app"),
        one("/r/a"),
        one("/r/a/.claude/worktrees/x"),
        one("/r/a/y"),
        one("/r/a b"),
    ];
    let count = |at: &str| inside(Path::new(at), Path::new("/r/app"), &all);
    assert_eq!(count("/r/a"), 2);
    assert_eq!(count("/r/a b"), 0, "by whole names");
    // The repository itself, which is no working folder when it is bare.
    let bare = Path::new("/r/a b/app.git");
    assert_eq!(inside(Path::new("/r/a b"), bare, &all), 1);
}

#[test]
fn what_would_go_unseen_blocks() {
    let clean = holds(0, 0, false);
    let base = base();
    let facts = |inside, holds| {
        judge(&Facts {
            at: &at(),
            holds: Some(holds),
            base: Some(&base),
            used: false,
            lock: Lock::None,
            shared: false,
            inside,
        })
    };
    assert_eq!(facts(1, &clean), Verdict::Blocked(Block::Inside(1)));
    let paused = Holds {
        paused: Some("a rebase"),
        ..clean.clone()
    };
    assert_eq!(
        facts(0, &paused),
        Verdict::Blocked(Block::Paused("a rebase"))
    );
}
