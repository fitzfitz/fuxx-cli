use std::fs;

use super::super::repo_tests::Repo;
use super::*;

#[test]
fn a_file_staged_and_edited_again_is_one() {
    let Some(repo) = Repo::new("read-files") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    fs::write(at.join("a.txt"), "2\n").unwrap();
    repo.run(&at, &["add", "a.txt"]);
    fs::write(at.join("a.txt"), "3\n").unwrap();
    fs::write(at.join("new.txt"), "x\n").unwrap();
    let base = base(&repo.git, &repo.root);
    let held = read(&repo.git, &repo.listed(&at), base.as_ref()).unwrap();
    assert_eq!(held.changes.entries.len(), 3);
    assert_eq!(held.files(), 2);
    assert_eq!(held.ahead, Some(0));
    assert!(held.touched.is_some());
}

#[test]
fn a_branch_s_own_commits_are_counted_newest_first() {
    let Some(repo) = Repo::new("read-ahead") else {
        return;
    };
    let at = repo.worktree("wt", "feat/x");
    repo.commit(&at, "b.txt", "second");
    repo.commit(&at, "c.txt", "third: with \"quotes\"");
    let base = base(&repo.git, &repo.root).unwrap();
    assert_eq!(base.name, "main");
    let held = read(&repo.git, &repo.listed(&at), Some(&base)).unwrap();
    assert_eq!(held.ahead, Some(2));
    let subjects: Vec<_> = held.commits.iter().map(|l| l.subject.as_str()).collect();
    assert_eq!(subjects, ["third: with \"quotes\"", "second"]);
    assert!(!held.orphans);
    // No default branch known: nothing is counted.
    let held = read(&repo.git, &repo.listed(&at), None).unwrap();
    assert_eq!((held.ahead, held.commits.len()), (None, 0));
}

/// "In the default branch" is the local one or origin's: a commit pushed to origin's by someone else
/// and not pulled yet isn't this worktree's own.
#[test]
fn a_commit_only_origin_s_default_branch_has_is_not_ahead() {
    let Some(repo) = Repo::new("read-origin") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    repo.commit(&at, "b.txt", "second");
    let origin = repo.base.join("origin.git");
    let origin = origin.to_str().unwrap();
    repo.run(&repo.base, &["init", "-q", "--bare", "-b", "main", origin]);
    repo.run(&repo.root, &["remote", "add", "origin", origin]);
    repo.run(&at, &["push", "-q", "origin", "HEAD:main"]);
    repo.run(&repo.root, &["fetch", "-q", "origin"]);
    let base = base(&repo.git, &repo.root).unwrap();
    assert_eq!(base.name, "main");
    assert_eq!(base.refs, ["refs/remotes/origin/main", "refs/heads/main"]);
    let held = read(&repo.git, &repo.listed(&at), Some(&base)).unwrap();
    assert_eq!(held.ahead, Some(0));
}

#[test]
fn a_detached_commit_nothing_holds_is_an_orphan() {
    let Some(repo) = Repo::new("read-orphan") else {
        return;
    };
    let at = repo.detached("wt");
    let base = base(&repo.git, &repo.root);
    assert!(
        !read(&repo.git, &repo.listed(&at), base.as_ref())
            .unwrap()
            .orphans
    );
    repo.commit(&at, "b.txt", "second");
    assert!(
        read(&repo.git, &repo.listed(&at), base.as_ref())
            .unwrap()
            .orphans
    );
    repo.run(&at, &["tag", "kept"]);
    assert!(
        !read(&repo.git, &repo.listed(&at), base.as_ref())
            .unwrap()
            .orphans
    );
}

/// A branch with no commit yet, and a folder that is no worktree.
#[test]
fn no_commit_yet_reads_and_no_repository_does_not() {
    let Some(repo) = Repo::new("read-unborn") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    repo.run(&at, &["checkout", "-q", "--orphan", "fresh"]);
    let base = base(&repo.git, &repo.root);
    let held = read(&repo.git, &repo.listed(&at), base.as_ref()).unwrap();
    assert_eq!((held.ahead, held.files()), (Some(0), 1));
    let gone = Listed {
        path: repo.base.join("nowhere"),
        ..repo.listed(&at)
    };
    assert_eq!(read(&repo.git, &gone, base.as_ref()), None);
}

/// A rebase stopped half way keeps what it stashed in the worktree's own git folder, and says nothing in `git status`.
#[test]
fn a_paused_rebase_is_told() {
    let Some(repo) = Repo::new("read-paused") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    let told = |repo: &Repo| read(&repo.git, &repo.listed(&at), None).unwrap();
    assert_eq!(told(&repo).paused, None);
    fs::write(at.join("a.txt"), "mine\n").unwrap();
    let editor = "sequence.editor=printf 'break\\n' >";
    let rebase = ["-c", editor, "rebase", "-q", "-i", "--autostash", "HEAD"];
    repo.run(&at, &rebase);
    let holds = told(&repo);
    assert_eq!(holds.files(), 0, "git status says nothing");
    assert_eq!(holds.paused, Some("a rebase"));
}
