use std::fs;
use std::path::Path;

use super::super::repo_tests::Repo;
use super::*;

/// Nobody works there, and a lock is what the caller says.
fn free(_: &Listed) -> (bool, Lock) {
    (false, Lock::None)
}

fn go(repo: &Repo, asked: &Listed) -> Result<Branch, Refused> {
    remove(&repo.git, &repo.root, asked, Branch::Goes, &free)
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
        .worktrees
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
        remove(&repo.git, &repo.root, &asked, Branch::Goes, &move |_| {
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
    let used = remove(
        &repo.git,
        &repo.root,
        &repo.listed(&at),
        Branch::Goes,
        &|_| (true, Lock::None),
    );
    assert_eq!(blocked(used), Block::Used);
    assert_eq!(blocked(go(&repo, &repo.listed(&repo.root))), Block::Main);
}

/// git refuses a worktree with a submodule in it: its own words, and everything still there.
#[test]
fn a_submodule_inside_is_git_s_to_refuse() {
    let Some(repo) = Repo::new("remove-submodule") else {
        return;
    };
    let lib = repo.other("lib");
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

/// The review's Critical 1: a worktree in an ignored folder of another one shows nowhere in the other's status, and git
/// deletes it with the rest, locked or not.
#[test]
fn a_worktree_inside_another_is_never_taken_along() {
    let Some(repo) = Repo::new("remove-inside") else {
        return;
    };
    let ignored = repo.root.join(".git/info/exclude");
    fs::write(ignored, "**/.claude/worktrees/\n").unwrap();
    let outer = repo.worktree("outer", "outer");
    let inner = repo.worktree("outer/.claude/worktrees/inner", "inner");
    fs::write(inner.join("a.txt"), "work\n").unwrap();
    let lock = ["worktree", "lock", inner.to_str().unwrap()];
    repo.run(&repo.root, &lock);
    let asked = repo.listed(&outer);
    assert_eq!(blocked(go(&repo, &asked)), Block::Inside(1));
    assert_eq!(fs::read_to_string(inner.join("a.txt")).unwrap(), "work\n");
}

/// Files git was told to overlook, and a file written after everything was read where git's own check is off.
#[test]
fn what_git_does_not_show_blocks() {
    let Some(repo) = Repo::new("remove-hidden") else {
        return;
    };
    for flag in ["--skip-worktree", "--assume-unchanged"] {
        let at = repo.worktree(flag, flag.trim_start_matches('-'));
        repo.run(&at, &["update-index", flag, "a.txt"]);
        fs::write(at.join("a.txt"), "mine\n").unwrap();
        let asked = repo.listed(&at);
        assert_eq!(blocked(go(&repo, &asked)), Block::Hidden(1), "{flag}");
        assert_eq!(fs::read_to_string(at.join("a.txt")).unwrap(), "mine\n");
        // One that isn't there at all (a sparse checkout) hides nothing.
        fs::remove_file(at.join("a.txt")).unwrap();
        assert_eq!(go(&repo, &asked), Ok(Branch::Goes), "{flag}");
    }

    repo.run(&repo.root, &["config", "status.showUntrackedFiles", "no"]);
    let at = repo.worktree("late", "late");
    let late = |l: &Listed| {
        fs::write(l.path.join("late.txt"), "x").unwrap();
        (false, Lock::None)
    };
    let asked = repo.listed(&at);
    let result = remove(&repo.git, &repo.root, &asked, Branch::Goes, &late);
    assert!(matches!(result, Err(Refused::Git(_))), "{result:?}");
    assert!(at.join("late.txt").exists());
}

/// The question said the branch stays; merged since, it would go. It is asked about anew instead.
#[test]
fn a_branch_said_to_stay_never_goes() {
    let Some(repo) = Repo::new("remove-said") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    repo.commit(&at, "b.txt", "second");
    let asked = repo.listed(&at);
    repo.run(&repo.root, &["merge", "-q", "wt"]);
    let said = |said| remove(&repo.git, &repo.root, &asked, said, &free);
    assert_eq!(said(Branch::Stays(1)), Err(Refused::Changed));
    assert_eq!(said(Branch::Kept), Err(Refused::Changed));
    assert!(at.exists() && repo.has_ref("refs/heads/wt"));
    assert_eq!(said(Branch::Goes), Ok(Branch::Goes));
}

/// A bare repository has no main folder: git is asked in the repository, which no delete takes away.
#[test]
fn a_bare_repository_s_worktrees_go_one_after_another() {
    let Some(repo) = Repo::new("remove-bare") else {
        return;
    };
    let bare = repo.base.join("app.git");
    let from = repo.root.to_str().unwrap();
    let clone = ["clone", "-q", "--bare", from, bare.to_str().unwrap()];
    repo.run(&repo.base, &clone);
    let add = |name: &str| {
        let at = repo.base.join(name);
        let add = ["worktree", "add", "-q", "-b", name, at.to_str().unwrap()];
        repo.run(&bare, &add);
        at
    };
    let (a, b) = (add("a"), add("b"));
    let listing = super::super::list(&repo.git, &a).unwrap();
    assert_eq!(listing.home, bare);
    for (at, asked) in [&a, &b].into_iter().zip(&listing.worktrees) {
        assert_eq!(&asked.path, at);
        let gone = remove(&repo.git, &listing.home, asked, Branch::Goes, &free);
        assert_eq!(gone, Ok(Branch::Goes));
        assert!(!at.exists());
    }
    assert_eq!(repo.run(&bare, &["branch", "--list", "a", "b"]), "");
}

/// git stops in the middle: it says so of what is left, not that nothing went.
#[test]
fn one_half_deleted_is_told_apart() {
    use std::os::unix::fs::PermissionsExt;
    let Some(repo) = Repo::new("remove-partly") else {
        return;
    };
    let at = repo.worktree("wt", "wt");
    fs::write(repo.root.join(".git/info/exclude"), "target\n").unwrap();
    let shut = at.join("target");
    fs::create_dir(&shut).unwrap();
    fs::write(shut.join("x"), "x").unwrap();
    let mode = |m| fs::set_permissions(&shut, fs::Permissions::from_mode(m)).unwrap();
    mode(0o555);
    let result = go(&repo, &repo.listed(&at));
    mode(0o755);
    match result {
        Err(Refused::Partly(words)) => assert!(words.contains("Permission denied"), "{words}"),
        r => panic!("{r:?}"),
    }
    assert!(shut.join("x").exists() && !listed(&repo, &at));
    assert!(repo.has_ref("refs/heads/wt"), "its branch stays");
}

/// A folder moved to another place with a link left behind: git keeps the old path of one worktree and the new one of the
/// other, and they are still one in the other.
#[test]
fn one_inside_is_seen_through_a_link() {
    let Some(repo) = Repo::new("remove-link") else {
        return;
    };
    let ignored = repo.root.join(".git/info/exclude");
    fs::write(ignored, "**/.claude/worktrees/\n").unwrap();
    let old = repo.base.join("old");
    fs::create_dir(&old).unwrap();
    let outer = repo.worktree("old/outer", "outer");
    fs::rename(&old, repo.base.join("new")).unwrap();
    std::os::unix::fs::symlink(repo.base.join("new"), &old).unwrap();
    let inner = repo.worktree("new/outer/.claude/worktrees/inner", "inner");
    assert_eq!(blocked(go(&repo, &repo.listed(&outer))), Block::Inside(1));
    assert!(inner.exists());
}
