use std::collections::HashSet;

use super::*;
use crate::branch_edit::NotDone;
use crate::branch_list::Track;
use crate::branch_name::BadName;
use crate::worktrees::repo_tests::Repo;

fn repo(name: &str) -> Option<Repo> {
    let repo = Repo::new(&format!("rename-{name}"))?;
    repo.run(&repo.root, &["branch", "feat"]);
    Some(repo)
}

fn branch(name: &str, upstream: Option<&str>, track: Track) -> LocalRef {
    LocalRef {
        name: name.into(),
        upstream: upstream.map(String::from),
        track,
        date: 0,
        subject: String::new(),
        commit: "1".into(),
        worktree: None,
        linked: false,
    }
}

#[test]
fn it_takes_its_settings_and_its_worktree_along() {
    let Some(repo) = repo("follows") else {
        return println!("skipped: no git");
    };
    let at = repo.worktree("wt", "tree");
    repo.run(&repo.root, &["config", "branch.tree.description", "mine"]);
    rename(&repo.git, &repo.root, "tree", "tree/new").unwrap();
    assert!(!repo.has_ref("refs/heads/tree"));
    assert_eq!(repo.listed(&at).branch.as_deref(), Some("tree/new"));
    let kept = repo.run(&repo.root, &["config", "branch.tree/new.description"]);
    assert_eq!(kept, "mine");
    // Back again: its own name is in nobody's way.
    rename(&repo.git, &repo.root, "tree/new", "tree").unwrap();
    assert_eq!(repo.listed(&at).branch.as_deref(), Some("tree"));
}

#[test]
fn a_bad_name_changes_nothing() {
    let Some(repo) = repo("bad") else {
        return println!("skipped: no git");
    };
    let to = |new: &str| rename(&repo.git, &repo.root, "feat", new);
    assert_eq!(to("Feat"), Err(NotDone::Name(BadName::Branch)));
    assert_eq!(to("main"), Err(NotDone::Name(BadName::Branch)));
    assert_eq!(to("a..b"), Err(NotDone::Name(BadName::Refused)));
    let beside = BadName::Beside("main".into());
    assert_eq!(to("main/x"), Err(NotDone::Name(beside)));
    assert!(repo.has_ref("refs/heads/feat"));
}

/// git would refuse the next push of a branch whose upstream has another name.
#[test]
fn a_gone_upstream_is_dropped() {
    let Some(repo) = repo("gone") else {
        return println!("skipped: no git");
    };
    let run = |args: &[&str]| repo.run(&repo.root, args);
    let origin = repo.base.join("origin.git");
    run(&["init", "-q", "--bare", origin.to_str().unwrap()]);
    run(&["remote", "add", "origin", origin.to_str().unwrap()]);
    run(&["push", "-q", "-u", "origin", "main", "feat"]);
    assert_eq!(
        rename(&repo.git, &repo.root, "feat", "other"),
        Err(NotDone::Rename(NoRename::OnOrigin))
    );
    run(&["push", "-q", "origin", ":feat"]);
    run(&["fetch", "-q", "--prune"]);
    rename(&repo.git, &repo.root, "feat", "other").unwrap();
    let up = run(&["for-each-ref", "--format=%(upstream)", "refs/heads/other"]);
    assert_eq!(up, "");
    run(&["switch", "-q", "other"]);
    run(&["push", "-q", "-u", "origin", "HEAD"]);
}

#[test]
fn some_keep_their_name() {
    let base = Base {
        name: "main".into(),
        refs: vec!["refs/heads/main".into()],
    };
    let none = HashSet::new();
    let may = |b: &LocalRef, origin: &[RemoteRef], held| may_rename(b, Some(&base), origin, held);
    let feat = branch("feat", None, Track::None);
    assert_eq!(may(&feat, &[], Some(&none)), Ok(()));
    let main = branch("main", None, Track::None);
    assert_eq!(may(&main, &[], Some(&none)), Err(NoRename::Default));
    // On origin: by the branch it tracks, or by one of its name.
    let tracks = branch("feat", Some("origin/feat"), Track::Even);
    assert_eq!(may(&tracks, &[], Some(&none)), Err(NoRename::OnOrigin));
    let there = RemoteRef {
        name: "feat".into(),
        date: 0,
        subject: String::new(),
        author: String::new(),
    };
    assert_eq!(may(&feat, &[there], Some(&none)), Err(NoRename::OnOrigin));
    let fork = branch("feat", Some("fork/feat"), Track::Even);
    assert_eq!(may(&fork, &[], Some(&none)), Err(NoRename::OnOrigin));
    let gone = branch("feat", Some("origin/feat"), Track::Gone);
    assert_eq!(may(&gone, &[], Some(&none)), Ok(()));
    let held = HashSet::from(["feat".to_string()]);
    assert_eq!(may(&feat, &[], Some(&held)), Err(NoRename::Held));
    // No answer is no.
    assert_eq!(may(&feat, &[], None), Err(NoRename::Held));
}

/// Cut from origin's main, git makes that its upstream; it isn't on origin itself.
#[test]
fn one_cut_from_origins_main_gets_a_new_name() {
    let Some(repo) = repo("cut") else {
        return println!("skipped: no git");
    };
    let run = |args: &[&str]| repo.run(&repo.root, args);
    let origin = repo.base.join("origin.git");
    run(&["init", "-q", "--bare", origin.to_str().unwrap()]);
    run(&["remote", "add", "origin", origin.to_str().unwrap()]);
    run(&["push", "-q", "-u", "origin", "main"]);
    run(&["branch", "-q", "--track", "cut", "origin/main"]);
    rename(&repo.git, &repo.root, "cut", "other").unwrap();
    let up = run(&["for-each-ref", "--format=%(upstream)", "refs/heads/other"]);
    assert_eq!(up, "refs/remotes/origin/main");
}

#[test]
fn one_under_two_names_keeps_them() {
    let Some(repo) = repo("linked") else {
        return println!("skipped: no git");
    };
    let link = ["symbolic-ref", "refs/heads/old", "refs/heads/feat"];
    repo.run(&repo.root, &link);
    for name in ["old", "feat"] {
        let done = rename(&repo.git, &repo.root, name, "new");
        assert_eq!(done, Err(NotDone::Rename(NoRename::Linked)), "{name}");
    }
}
