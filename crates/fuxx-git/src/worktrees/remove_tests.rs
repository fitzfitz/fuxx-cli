use std::fs;
use std::path::Path;

use super::super::repo_tests::Repo;
use super::*;

/// Nobody works there, and a lock is what the caller says.
fn free(_: &Listed) -> (bool, Lock) {
    (false, Lock::None)
}

fn go(repo: &Repo, asked: &Listed) -> Result<Branch, Refused> {
    remove(&repo.git, &repo.root, asked, &free)
}

fn blocked(result: Result<Branch, Refused>) -> Block {
    match result {
        Err(Refused::Blocked(b)) => b,
        r => panic!("{r:?}"),
    }
}

fn listed(repo: &Repo, path: &Path) -> bool {
    super::super::list(&repo.git, &repo.root)
        .unwrap()
        .iter()
        .any(|l| l.path == path)
}

#[test]
fn a_merged_branch_goes_with_its_settings_and_ignored_files() {
    let Some(repo) = Repo::new("remove-merged") else {
        return;
    };
    let at = repo.worktree("my wt", "feat/x");
    repo.run(&repo.root, &["config", "branch.feat/x.remote", "origin"]);
    fs::write(repo.root.join(".git/info/exclude"), "target\n.env\n").unwrap();
    fs::create_dir(at.join("target")).unwrap();
    fs::write(at.join("target/big"), "x").unwrap();
    fs::write(at.join(".env"), "A=1\n").unwrap();
    assert_eq!(go(&repo, &repo.listed(&at)), Ok(Branch::Goes));
    assert!(!at.exists());
    assert!(!repo.has_ref("refs/heads/feat/x"));
    let config = fs::read_to_string(repo.root.join(".git/config")).unwrap();
    assert!(!config.contains("feat/x"), "{config}");
}

#[test]
fn an_untracked_file_blocks() {
    let Some(repo) = Repo::new("remove-untracked") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    fs::write(at.join("new.txt"), "x\n").unwrap();
    assert_eq!(blocked(go(&repo, &repo.listed(&at))), Block::Files(1));
    assert!(at.join("new.txt").exists() && repo.has_ref("refs/heads/wt"));
}

#[test]
fn a_branch_with_its_own_commits_stays() {
    let Some(repo) = Repo::new("remove-ahead") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    repo.commit(&at, "b.txt", "second");
    let asked = repo.listed(&at);
    assert_eq!(go(&repo, &asked), Ok(Branch::Stays(1)));
    assert!(!at.exists());
    assert_eq!(repo.run(&repo.root, &["rev-parse", "wt"]), asked.head);
}

/// Review Focus 1: the default branch checked out in a linked worktree passes "all of it is in the
/// default branch", and stays.
#[test]
fn the_default_branch_stays() {
    let Some(repo) = Repo::new("remove-default") else {
        return;
    };
    repo.run(&repo.root, &["switch", "-q", "-c", "work"]);
    let at = repo.base.join("wt");
    repo.run(
        &repo.root,
        &["worktree", "add", "-q", at.to_str().unwrap(), "main"],
    );
    assert_eq!(go(&repo, &repo.listed(&at)), Ok(Branch::Kept));
    assert!(!at.exists() && repo.has_ref("refs/heads/main"));
}

#[test]
fn a_branch_another_worktree_has_stays() {
    let Some(repo) = Repo::new("remove-shared") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    let other = repo.base.join("other");
    let other = other.to_str().unwrap();
    repo.run(&repo.root, &["worktree", "add", "-q", "-f", other, "wt"]);
    assert_eq!(go(&repo, &repo.listed(&at)), Ok(Branch::Kept));
    assert!(repo.has_ref("refs/heads/wt"));
}

/// Review Focus 2: what the question said must still be so.
#[test]
fn what_changed_since_the_question_blocks() {
    let Some(repo) = Repo::new("remove-changed") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    let asked = repo.listed(&at);
    fs::write(at.join("b.txt"), "x\n").unwrap();
    assert_eq!(blocked(go(&repo, &asked)), Block::Files(1));
    repo.commit(&at, "b.txt", "second");
    assert_eq!(go(&repo, &asked), Err(Refused::Changed));
    assert!(at.exists());
    // Asked anew, it goes and the branch stays.
    assert_eq!(go(&repo, &repo.listed(&at)), Ok(Branch::Stays(1)));
    assert_eq!(go(&repo, &asked), Err(Refused::Changed), "gone already");
}

#[test]
fn a_detached_commit_blocks() {
    let Some(repo) = Repo::new("remove-orphan") else {
        return;
    };
    let at = repo.detached("wt");
    repo.commit(&at, "b.txt", "second");
    assert_eq!(blocked(go(&repo, &repo.listed(&at))), Block::Orphans);
    repo.run(&at, &["reset", "-q", "--hard", "main"]);
    assert_eq!(go(&repo, &repo.listed(&at)), Ok(Branch::None));
    assert!(!at.exists());
}

#[test]
fn a_lock_goes_only_when_its_process_is_gone() {
    let Some(repo) = Repo::new("remove-lock") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    let path = at.to_str().unwrap();
    repo.run(&repo.root, &["worktree", "lock", "--reason", "why", path]);
    let asked = repo.listed(&at);
    let as_told = |lock: Lock| {
        remove(&repo.git, &repo.root, &asked, &move |_| {
            (false, lock.clone())
        })
    };
    assert_eq!(blocked(as_told(Lock::Live)), Block::Locked("why".into()));
    assert_eq!(repo.listed(&at).lock.as_deref(), Some("why"));
    assert_eq!(as_told(Lock::Gone), Ok(Branch::Goes));
    assert!(!at.exists());
}

#[test]
fn a_tab_there_blocks() {
    let Some(repo) = Repo::new("remove-used") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    let used = remove(&repo.git, &repo.root, &repo.listed(&at), &|_| {
        (true, Lock::None)
    });
    assert_eq!(blocked(used), Block::Used);
    assert_eq!(blocked(go(&repo, &repo.listed(&repo.root))), Block::Main);
}

/// git refuses a worktree with a submodule in it: its own words, and everything still there.
#[test]
fn a_submodule_inside_is_git_s_to_refuse() {
    let Some(repo) = Repo::new("remove-submodule") else {
        return;
    };
    let lib = repo.base.join("lib");
    fs::create_dir(&lib).unwrap();
    repo.run(&lib, &["init", "-q", "-b", "main"]);
    repo.commit(&lib, "l.txt", "lib");
    let at = repo.worktree("wt", "wt");
    repo.run(
        &at,
        &["submodule", "--quiet", "add", lib.to_str().unwrap(), "lib"],
    );
    repo.run(&at, &["commit", "-q", "-m", "with lib"]);
    match go(&repo, &repo.listed(&at)) {
        Err(Refused::Git(words)) => assert!(words.contains("submodules"), "{words}"),
        r => panic!("{r:?}"),
    }
    assert!(at.join("lib/l.txt").exists() && listed(&repo, &at));
    assert!(repo.has_ref("refs/heads/wt"));
}

/// A branch that moved after the folder went isn't deleted: `Kept`, not an error.
#[test]
fn a_branch_that_moved_is_kept() {
    let Some(repo) = Repo::new("remove-moved") else {
        return;
    };
    let old = repo.run(&repo.root, &["rev-parse", "HEAD"]);
    repo.run(&repo.root, &["branch", "moved"]);
    repo.commit(&repo.root, "b.txt", "second");
    repo.run(&repo.root, &["branch", "-f", "moved", "main"]);
    assert!(!drop_branch(&repo.git, &repo.root, "moved", &old));
    assert!(repo.has_ref("refs/heads/moved"));
}
