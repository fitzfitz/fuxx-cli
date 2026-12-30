use std::fs;
use std::path::Path;

use super::*;
use crate::branch_edit::{NotDone, held};
use crate::branch_list::Track;
use crate::worktrees::repo_tests::Repo;

fn base() -> Base {
    Base {
        name: "main".into(),
        refs: vec!["refs/heads/main".into()],
    }
}

fn branch(name: &str) -> LocalRef {
    LocalRef {
        name: name.into(),
        upstream: None,
        track: Track::None,
        date: 0,
        subject: String::new(),
        commit: "1".into(),
        worktree: None,
        linked: false,
    }
}

/// The spec's table, a line each.
#[test]
fn what_may_go() {
    let base = base();
    let feat = branch("feat");
    let ok = DeleteFacts {
        branch: &feat,
        base: Some(&base),
        held: Some(false),
        ahead: Some(0),
    };
    assert_eq!(may_delete(&ok), Ok(()));
    let main = branch("main");
    let f = DeleteFacts {
        branch: &main,
        ..ok
    };
    assert_eq!(may_delete(&f), Err(NoDelete::Default));
    let open = LocalRef {
        worktree: Some("/w".into()),
        linked: false,
        ..feat.clone()
    };
    let f = DeleteFacts {
        branch: &open,
        ..ok
    };
    assert_eq!(may_delete(&f), Err(NoDelete::Worktree));
    let f = DeleteFacts {
        held: Some(true),
        ..ok
    };
    assert_eq!(may_delete(&f), Err(NoDelete::Held));
    let f = DeleteFacts {
        ahead: Some(2),
        ..ok
    };
    assert_eq!(may_delete(&f), Err(NoDelete::Ahead(2)));
    for f in [
        DeleteFacts { base: None, ..ok },
        DeleteFacts { held: None, ..ok },
        DeleteFacts { ahead: None, ..ok },
    ] {
        assert_eq!(may_delete(&f), Err(NoDelete::Unknown));
    }
}

impl Repo {
    fn commit_of(&self, name: &str) -> String {
        self.run(&self.root, &["rev-parse", &format!("refs/heads/{name}")])
    }

    fn delete(&self, name: &str) -> Result<(), NotDone> {
        delete(&self.git, &self.root, name, &self.commit_of(name))
    }

    /// `git …` in `dir`, whether it works or stops half way.
    fn attempt(&self, dir: &Path, args: &[&str]) {
        let _ = std::process::Command::new(&self.git)
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
    }

    /// `top` on `mid` on `main`, every one of them changing `a.txt`, main having moved on.
    fn stack(&self) -> std::path::PathBuf {
        let at = self.worktree("wt", "mid");
        self.commit(&at, "a.txt", "mid");
        self.run(&at, &["switch", "-q", "-c", "top"]);
        self.commit(&at, "b.txt", "top");
        self.commit(&self.root, "a.txt", "main moves");
        at
    }
}

#[test]
fn a_merged_one_goes_with_its_settings_and_origins_stays() {
    let Some(repo) = Repo::new("delete-merged") else {
        return println!("skipped: no git");
    };
    let run = |args: &[&str]| repo.run(&repo.root, args);
    let origin = repo.base.join("origin.git");
    run(&["branch", "feat"]);
    run(&["init", "-q", "--bare", origin.to_str().unwrap()]);
    run(&["remote", "add", "origin", origin.to_str().unwrap()]);
    run(&["push", "-q", "-u", "origin", "main", "feat"]);
    assert_eq!(repo.delete("feat"), Ok(()));
    assert!(!repo.has_ref("refs/heads/feat"));
    assert!(repo.has_ref("refs/remotes/origin/feat"));
    assert!(run(&["ls-remote", "origin", "feat"]).contains("refs/heads/feat"));
    assert!(!run(&["config", "--list", "--local"]).contains("branch.feat."));
}

/// Merged on origin, where the local main hasn't come yet, is merged.
#[test]
fn either_default_branch_counts() {
    let Some(repo) = Repo::new("delete-origin-main") else {
        return println!("skipped: no git");
    };
    let run = |args: &[&str]| repo.run(&repo.root, args);
    run(&["switch", "-q", "-c", "feat"]);
    repo.commit(&repo.root, "b.txt", "feat");
    run(&["update-ref", "refs/remotes/origin/main", "feat"]);
    run(&["switch", "-q", "main"]);
    assert_eq!(repo.delete("feat"), Ok(()));
}

#[test]
fn work_that_is_nowhere_else_stays() {
    let Some(repo) = Repo::new("delete-ahead") else {
        return println!("skipped: no git");
    };
    let run = |args: &[&str]| repo.run(&repo.root, args);
    run(&["switch", "-q", "-c", "feat"]);
    repo.commit(&repo.root, "b.txt", "one");
    repo.commit(&repo.root, "b.txt", "two");
    run(&["switch", "-q", "main"]);
    let no = Err(NotDone::Delete(NoDelete::Ahead(2)));
    assert_eq!(repo.delete("feat"), no);
    // Squashed into main: git can't tell, so it stays.
    run(&["merge", "-q", "--squash", "feat"]);
    run(&["commit", "-q", "-m", "squashed"]);
    assert_eq!(repo.delete("feat"), no);
    assert_eq!(repo.delete("main"), Err(NotDone::Delete(NoDelete::Default)));
    assert!(repo.has_ref("refs/heads/feat"));
}

#[test]
fn one_a_worktree_has_stays_its_folder_gone_or_not() {
    let Some(repo) = Repo::new("delete-worktree") else {
        return println!("skipped: no git");
    };
    let at = repo.worktree("wt", "feat");
    let no = Err(NotDone::Delete(NoDelete::Worktree));
    assert_eq!(repo.delete("feat"), no);
    fs::rename(&at, repo.base.join("moved")).unwrap();
    assert_eq!(repo.delete("feat"), no);
    assert!(repo.has_ref("refs/heads/feat"));
}

/// git shows such a branch as in no worktree, and its plain delete takes it.
#[test]
fn a_branch_in_a_rebase_is_held() {
    let Some(repo) = Repo::new("delete-rebase") else {
        return println!("skipped: no git");
    };
    let at = repo.stack();
    repo.run(&repo.root, &["branch", "free"]);
    assert_eq!(held(&repo.git, &repo.root), Some(Default::default()));
    repo.attempt(&at, &["rebase", "--update-refs", "main"]);
    let now = held(&repo.git, &repo.root).unwrap();
    assert!(now.contains("top") && now.contains("mid"), "{now:?}");
    assert!(!now.contains("free"));
    // Asked from inside the worktree too, and with its folder gone.
    assert_eq!(held(&repo.git, &at), Some(now.clone()));
    fs::rename(&at, repo.base.join("moved")).unwrap();
    assert_eq!(held(&repo.git, &repo.root), Some(now));
}

#[test]
fn a_branch_in_a_bisect_is_held() {
    let Some(repo) = Repo::new("delete-bisect") else {
        return println!("skipped: no git");
    };
    let at = repo.worktree("wt", "feat");
    repo.commit(&at, "b.txt", "one");
    repo.commit(&at, "b.txt", "two");
    repo.run(&at, &["bisect", "start", "feat", "main"]);
    let now = held(&repo.git, &repo.root).unwrap();
    assert!(now.contains("feat"), "{now:?}");
}

#[test]
fn a_rebase_begun_meanwhile_keeps_it() {
    let Some(repo) = Repo::new("delete-meanwhile") else {
        return println!("skipped: no git");
    };
    let at = repo.stack();
    // Everything of them is on origin's main: only the rebase stands in the way.
    repo.run(
        &repo.root,
        &["update-ref", "refs/remotes/origin/main", "top"],
    );
    repo.attempt(&at, &["rebase", "--update-refs", "main"]);
    for name in ["top", "mid"] {
        let no = Err(NotDone::Delete(NoDelete::Held));
        assert_eq!(repo.delete(name), no, "{name}");
        assert!(repo.has_ref(&format!("refs/heads/{name}")));
    }
}

#[test]
fn a_branch_that_moved_stays() {
    let Some(repo) = Repo::new("delete-moved") else {
        return println!("skipped: no git");
    };
    repo.run(&repo.root, &["branch", "feat"]);
    let asked = repo.commit_of("feat");
    repo.commit(&repo.root, "b.txt", "more");
    repo.run(&repo.root, &["update-ref", "refs/heads/feat", "main"]);
    let no = delete(&repo.git, &repo.root, "feat", &asked);
    assert_eq!(no, Err(NotDone::Moved));
    assert!(repo.has_ref("refs/heads/feat"));
    let no = delete(&repo.git, &repo.root, "never", &asked);
    assert_eq!(no, Err(NotDone::Moved));
}

/// `git symbolic-ref` keeps an old name for a branch after a rename. git follows it: to delete the name is to delete the
/// branch, and to delete the branch leaves the name to nothing.
#[test]
fn one_under_two_names_stays() {
    let Some(repo) = Repo::new("delete-linked") else {
        return println!("skipped: no git");
    };
    let run = |args: &[&str]| repo.run(&repo.root, args);
    // Another name for main, which is checked out.
    run(&["symbolic-ref", "refs/heads/old", "refs/heads/main"]);
    assert_eq!(repo.delete("old"), Err(NotDone::Delete(NoDelete::Linked)));
    assert!(repo.has_ref("refs/heads/main"), "the branch itself");
    // The name is the default one, and the branch it leads to has a commit nobody else has.
    run(&["switch", "-q", "-c", "work"]);
    run(&["symbolic-ref", "-d", "refs/heads/old"]);
    run(&["branch", "-m", "main", "real"]);
    repo.commit(&repo.root, "b.txt", "mine");
    run(&["update-ref", "refs/heads/real", "work"]);
    run(&["reset", "-q", "--hard", "HEAD~1"]);
    run(&["symbolic-ref", "refs/heads/main", "refs/heads/real"]);
    let commit = repo.commit_of("real");
    assert_eq!(repo.delete("real"), Err(NotDone::Delete(NoDelete::Linked)));
    assert_eq!(repo.commit_of("real"), commit);
    // The way a worktree's branch goes with it.
    for name in ["main", "real"] {
        assert!(!drop_branch(&repo.git, &repo.root, name, &commit), "{name}");
        assert_eq!(repo.commit_of(name), commit);
    }
}
