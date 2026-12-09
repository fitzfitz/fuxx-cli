use super::*;
use std::time::Duration;

fn at(secs: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + secs)
}

fn sync(upstream: Upstream) -> Sync {
    Sync {
        head: Head::Branch("fix/x".into()),
        upstream,
        has_origin: true,
        fetched: Some(at(0)),
        base: None,
    }
}

/// Your ask (2026-11-12, "I cannot tell if my local branch is ahead/behind the source"): a
/// branch not on origin yet says where it stands against origin's default branch.
#[test]
fn a_local_branch_counts_against_origin_s_default() {
    let based = |ahead, behind| Sync {
        base: Some(Base {
            name: "origin/main".into(),
            ahead,
            behind,
        }),
        ..sync(Upstream::None)
    };
    let now = at(0);
    assert_eq!(
        line(&based(3, 0), now),
        (
            "Local only \u{b7} \u{2191}3 ahead of origin/main".into(),
            Tone::Faint
        )
    );
    assert_eq!(
        line(&based(0, 2), now),
        (
            "Local only \u{b7} \u{2193}2 behind origin/main".into(),
            Tone::Faint
        )
    );
    assert_eq!(
        line(&based(3, 2), now),
        (
            "Local only \u{b7} \u{2191}3 \u{2193}2 vs origin/main".into(),
            Tone::Faint
        )
    );
    assert_eq!(
        line(&based(0, 0), now),
        (
            "Local only \u{b7} even with origin/main".into(),
            Tone::Faint
        )
    );
    // Still Publish: the branch isn't on origin.
    assert_eq!(action(&based(3, 0)), Some(Action::Publish));
    // `rev-list --left-right --count HEAD...<base>`: ahead, then behind.
    assert_eq!(parse_counts("3\t2\n"), Some((3, 2)));
    assert_eq!(parse_counts("0\t0"), Some((0, 0)));
    assert_eq!(parse_counts("nope"), None);
}

fn track(ahead: u32, behind: u32) -> Upstream {
    Upstream::Track { ahead, behind }
}

#[test]
fn upstream_reads_git_words() {
    assert_eq!(upstream_of("", ""), Upstream::None);
    assert_eq!(upstream_of("refs/remotes/origin/x", ""), track(0, 0));
    assert_eq!(
        upstream_of("refs/remotes/origin/x", "[ahead 1]"),
        track(1, 0)
    );
    assert_eq!(
        upstream_of("refs/remotes/origin/x", "[behind 2]"),
        track(0, 2)
    );
    assert_eq!(
        upstream_of("refs/remotes/origin/x", "[ahead 1, behind 2]"),
        track(1, 2)
    );
    assert_eq!(
        upstream_of("refs/remotes/upstream/main", "[ahead 1]"),
        Upstream::Other("upstream/main".into()),
        "only origin's branches count"
    );
    assert_eq!(
        upstream_of("refs/heads/trunk", ""),
        Upstream::Other("trunk".into())
    );
    assert_eq!(
        upstream_of("refs/remotes/origin/x", "[gone]"),
        Upstream::Gone
    );
}

#[test]
fn one_action_at_most() {
    assert_eq!(action(&sync(track(0, 2))), Some(Action::Pull(2)));
    assert_eq!(action(&sync(track(1, 0))), Some(Action::Push(1)));
    assert_eq!(action(&sync(track(1, 2))), None, "diverged");
    assert_eq!(action(&sync(track(0, 0))), None, "up to date");
    assert_eq!(action(&sync(Upstream::None)), Some(Action::Publish));
    let no_origin = Sync {
        has_origin: false,
        ..sync(Upstream::None)
    };
    assert_eq!(action(&no_origin), None);
    assert!(!shows_fetch(&no_origin));
    assert_eq!(action(&sync(Upstream::Gone)), None);
    assert_eq!(action(&sync(Upstream::Other("upstream/main".into()))), None);
    let detached = Sync {
        head: Head::Detached("a1b2c3d".into()),
        ..sync(Upstream::None)
    };
    assert_eq!(action(&detached), None);
    let unborn = Sync {
        head: Head::Unborn("main".into()),
        ..sync(Upstream::None)
    };
    assert_eq!(action(&unborn), None, "nothing to publish yet");
}

#[test]
fn lines_read_as_the_spec() {
    let now = at(180);
    let l = |s: Sync| line(&s, now);
    assert_eq!(
        l(sync(track(0, 0))),
        (
            "\u{2713} Up to date \u{b7} fetched 3 min ago".into(),
            Tone::Good
        )
    );
    assert_eq!(
        l(sync(track(0, 2))),
        (
            "\u{2193}2 to pull \u{b7} fetched 3 min ago".into(),
            Tone::Faint
        )
    );
    assert_eq!(
        l(sync(track(1, 0))),
        (
            "\u{2191}1 to push \u{b7} fetched 3 min ago".into(),
            Tone::Faint
        )
    );
    assert_eq!(
        l(sync(track(1, 2))),
        (
            "\u{26a0} \u{2193}2 \u{2191}1 diverged \u{b7} merge or rebase in the terminal".into(),
            Tone::Warn
        )
    );
    assert_eq!(
        l(sync(Upstream::None)),
        ("Local only \u{b7} not on origin".into(), Tone::Faint)
    );
    assert_eq!(
        l(Sync {
            has_origin: false,
            ..sync(Upstream::None)
        }),
        ("No remote named origin".into(), Tone::Faint)
    );
    assert_eq!(
        l(sync(Upstream::Other("upstream/main".into()))),
        ("Tracks upstream/main \u{b7} not origin".into(), Tone::Faint)
    );
    assert_eq!(
        l(sync(Upstream::Gone)),
        ("Upstream gone \u{b7} fetched 3 min ago".into(), Tone::Faint)
    );
    assert_eq!(
        l(Sync {
            head: Head::Detached("a1b2c3d".into()),
            ..sync(Upstream::None)
        }),
        ("Detached HEAD".into(), Tone::Faint)
    );
    assert_eq!(
        l(Sync {
            fetched: None,
            ..sync(track(0, 2))
        }),
        ("\u{2193}2 to pull".into(), Tone::Faint)
    );
}

#[test]
fn ago_label_steps() {
    assert_eq!(ago_label(at(0), at(10)), "just now");
    assert_eq!(ago_label(at(0), at(180)), "3 min ago");
    assert_eq!(ago_label(at(0), at(2 * 3600)), "2 h ago");
    assert_eq!(ago_label(at(0), at(3 * 86_400)), "3 d ago");
    assert_eq!(
        ago_label(at(10), at(0)),
        "just now",
        "a clock that went back"
    );
}

#[test]
fn tips_and_working_words() {
    // The git words kept, each with what it does in plain words (your call, 2026-11-22:
    // "even tho non-developers, they need to learn as well").
    assert_eq!(
        tip(Action::Fetch, "x"),
        "Fetch from origin (check for new commits)"
    );
    assert_eq!(
        tip(Action::Pull(1), "x"),
        "Pull 1 commit from origin (bring it down here)"
    );
    assert_eq!(
        tip(Action::Pull(2), "x"),
        "Pull 2 commits from origin (bring them down here)"
    );
    assert_eq!(
        tip(Action::Push(1), "x"),
        "Push 1 commit to origin (send it up so others can see it)"
    );
    assert_eq!(
        tip(Action::Push(2), "x"),
        "Push 2 commits to origin (send them up so others can see them)"
    );
    assert_eq!(
        tip(Action::Publish, "feat/x"),
        "Publish feat/x to origin (put the branch up for others)"
    );
    assert_eq!(working_text(Action::Fetch), "Fetching\u{2026}");
    assert_eq!(working_text(Action::Pull(2)), "Pulling 2 commits\u{2026}");
    assert_eq!(working_text(Action::Push(1)), "Pushing 1 commit\u{2026}");
    assert_eq!(working_text(Action::Publish), "Publishing\u{2026}");
    assert_eq!(
        failed_text(Action::Pull(2), "Not possible to fast-forward"),
        "Pull failed: Not possible to fast-forward"
    );
    assert_eq!(
        failed_text(Action::Fetch, "error: x"),
        "Fetch failed: x",
        "git's own `error: ` prefix is dropped"
    );
    assert_eq!(failed_text(Action::Publish, "x"), "Publish failed: x");
}

#[test]
fn auto_fetch_due_after_five_minutes() {
    assert!(auto_fetch_due(None, at(0)));
    assert!(!auto_fetch_due(Some(at(0)), at(299)));
    assert!(auto_fetch_due(Some(at(0)), at(301)));
}

pub(crate) mod repo {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    pub fn temp(name: &str) -> PathBuf {
        let dir = fuxx_base::test_temp::dir(&format!("fuxx-branch-sync-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub fn git_in(git: &Path, dir: &Path, args: &[&str]) -> String {
        let out = Command::new(git)
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    pub fn commit_file(git: &Path, root: &Path, file: &str, text: &str) {
        fs::write(root.join(file), text).unwrap();
        git_in(git, root, &["add", "-A"]);
        git_in(git, root, &["commit", "-q", "-m", file]);
    }

    /// A bare `origin.git` with `main`, `work` cloned from it (tracking `main`), and
    /// `other`, a second clone to change origin from.
    pub fn fixture(name: &str, git: &Path) -> (PathBuf, PathBuf) {
        let base = temp(name);
        git_in(
            git,
            &base,
            &["init", "-q", "--bare", "-b", "main", "origin.git"],
        );
        let seed = base.join("seed");
        fs::create_dir_all(&seed).unwrap();
        git_in(git, &seed, &["init", "-q", "-b", "main"]);
        commit_file(git, &seed, "a.txt", "one\n");
        git_in(git, &seed, &["remote", "add", "origin", "../origin.git"]);
        git_in(git, &seed, &["push", "-q", "-u", "origin", "main"]);
        git_in(git, &base, &["clone", "-q", "origin.git", "work"]);
        git_in(git, &base, &["clone", "-q", "origin.git", "other"]);
        (base.join("work"), base.join("other"))
    }
}

#[test]
fn read_sees_a_real_repo() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (work, _other) = repo::fixture("read", &git);
    let s = read(&git, &work).expect("a repo");
    assert_eq!(s.head, Head::Branch("main".into()));
    assert_eq!(s.upstream, track(0, 0));
    assert!(s.has_origin);
    assert_eq!(s.fetched, None, "a clone writes no FETCH_HEAD");

    repo::commit_file(&git, &work, "b.txt", "two\n");
    assert_eq!(read(&git, &work).unwrap().upstream, track(1, 0));

    repo::git_in(&git, &work, &["fetch", "-q", "origin"]);
    assert!(read(&git, &work).unwrap().fetched.is_some());

    repo::git_in(&git, &work, &["switch", "-q", "-c", "feat/new"]);
    assert_eq!(read(&git, &work).unwrap().upstream, Upstream::None);

    repo::git_in(&git, &work, &["switch", "-q", "--detach"]);
    assert!(matches!(read(&git, &work).unwrap().head, Head::Detached(_)));

    repo::git_in(&git, &work, &["switch", "-q", "main"]);
    repo::git_in(&git, &work, &["remote", "remove", "origin"]);
    let s = read(&git, &work).unwrap();
    assert!(!s.has_origin);
    assert_eq!(s.upstream, Upstream::None, "its upstream went with origin");
}

/// M11x: a branch not on origin is counted against origin's default branch (`origin/HEAD`,
/// else `origin/main`).
#[test]
fn read_counts_a_local_branch_against_origin_s_default() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (work, other) = repo::fixture("base", &git);
    // On main (it has an upstream): no base.
    assert_eq!(read(&git, &work).unwrap().base, None);
    repo::git_in(&git, &work, &["switch", "-q", "-c", "feat/icons"]);
    repo::commit_file(&git, &work, "b.txt", "two\n");
    repo::commit_file(&git, &work, "c.txt", "three\n");
    let base = |ahead, behind| {
        Some(Base {
            name: "origin/main".into(),
            ahead,
            behind,
        })
    };
    assert_eq!(read(&git, &work).unwrap().base, base(2, 0));
    // origin's main moves on: one behind it too.
    repo::commit_file(&git, &other, "a.txt", "from other\n");
    repo::git_in(&git, &other, &["push", "-q", "origin", "main"]);
    repo::git_in(&git, &work, &["fetch", "-q", "origin"]);
    assert_eq!(read(&git, &work).unwrap().base, base(2, 1));
    // Without `origin/HEAD`: origin/main all the same.
    repo::git_in(&git, &work, &["remote", "set-head", "origin", "-d"]);
    assert_eq!(read(&git, &work).unwrap().base, base(2, 1));
}

/// `other` pushes a commit changing `a.txt`; `work` fetches it (now 1 behind).
fn origin_moves(git: &Path, work: &Path, other: &Path) {
    repo::commit_file(git, other, "a.txt", "from other\n");
    repo::git_in(git, other, &["push", "-q", "origin", "main"]);
    run(git, work, Action::Fetch, FetchMode::Auto).unwrap();
    assert_eq!(read(git, work).unwrap().upstream, track(0, 1));
}

#[test]
fn pull_fast_forwards() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (work, other) = repo::fixture("pull", &git);
    origin_moves(&git, &work, &other);
    run(&git, &work, Action::Pull(1), FetchMode::Auto).unwrap();
    assert_eq!(read(&git, &work).unwrap().upstream, track(0, 0));
    assert_eq!(
        std::fs::read_to_string(work.join("a.txt")).unwrap(),
        "from other\n"
    );
}

#[test]
fn pull_refuses_to_overwrite_local_changes() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (work, other) = repo::fixture("pull-dirty", &git);
    origin_moves(&git, &work, &other);
    std::fs::write(work.join("a.txt"), "mine, not committed\n").unwrap();
    let err = run(&git, &work, Action::Pull(1), FetchMode::Auto).unwrap_err();
    assert!(err.contains("overwritten"), "{err}");
    assert_eq!(
        std::fs::read_to_string(work.join("a.txt")).unwrap(),
        "mine, not committed\n",
        "the edit is untouched"
    );
    assert_eq!(read(&git, &work).unwrap().upstream, track(0, 1));
}

#[test]
fn pull_refuses_when_diverged() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (work, other) = repo::fixture("pull-diverged", &git);
    origin_moves(&git, &work, &other);
    repo::commit_file(&git, &work, "b.txt", "mine\n");
    let before = repo::git_in(&git, &work, &["rev-parse", "HEAD"]);
    assert!(run(&git, &work, Action::Pull(1), FetchMode::Auto).is_err());
    assert_eq!(repo::git_in(&git, &work, &["rev-parse", "HEAD"]), before);
}

#[test]
fn push_sends_a_local_commit() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (work, _other) = repo::fixture("push", &git);
    repo::commit_file(&git, &work, "b.txt", "mine\n");
    assert_eq!(read(&git, &work).unwrap().upstream, track(1, 0));
    run(&git, &work, Action::Push(1), FetchMode::Auto).unwrap();
    assert_eq!(read(&git, &work).unwrap().upstream, track(0, 0));
}

#[test]
fn publish_makes_the_branch_on_origin() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (work, _other) = repo::fixture("publish", &git);
    repo::git_in(&git, &work, &["switch", "-q", "-c", "feat/new"]);
    assert_eq!(action(&read(&git, &work).unwrap()), Some(Action::Publish));
    run(&git, &work, Action::Publish, FetchMode::Auto).unwrap();
    let remote = repo::git_in(&git, &work, &["ls-remote", "--heads", "origin"]);
    assert!(remote.contains("refs/heads/feat/new"), "{remote}");
    assert_eq!(read(&git, &work).unwrap().upstream, track(0, 0));
}

/// A tag with the branch's name (review): `--short` would say `heads/main`; the bar must
/// still read `main` and its upstream.
#[test]
fn a_tag_named_like_the_branch_changes_nothing() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (work, _other) = repo::fixture("tag", &git);
    repo::git_in(&git, &work, &["tag", "main"]);
    let s = read(&git, &work).unwrap();
    assert_eq!(s.head, Head::Branch("main".into()));
    assert_eq!(s.upstream, track(0, 0));
    assert_eq!(action(&s), None, "no Publish for a tracked branch");
}

/// A pull that fetches first prints `From …` before git's refusal (review): the refusal
/// is what the bar says.
#[test]
fn pull_without_fetching_first_says_why_it_refused() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (work, other) = repo::fixture("pull-nofetch", &git);
    repo::commit_file(&git, &other, "a.txt", "from other\n");
    repo::git_in(&git, &other, &["push", "-q", "origin", "main"]);
    std::fs::write(work.join("a.txt"), "mine\n").unwrap();
    let err = run(&git, &work, Action::Pull(1), FetchMode::Auto).unwrap_err();
    assert!(err.contains("overwritten"), "{err}");
}

/// A rejected push starts with `To …` (review): the bar says it was rejected.
#[test]
fn a_rejected_push_says_rejected() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (work, other) = repo::fixture("push-rejected", &git);
    repo::commit_file(&git, &other, "a.txt", "from other\n");
    repo::git_in(&git, &other, &["push", "-q", "origin", "main"]);
    repo::commit_file(&git, &work, "b.txt", "mine\n");
    let err = run(&git, &work, Action::Push(1), FetchMode::Auto).unwrap_err();
    assert!(err.contains("rejected"), "{err}");
}
