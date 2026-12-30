//! `make_on` for a branch that is there already, on real throwaway repositories.

use std::fs;

use super::super::repo_tests::Repo;
use super::tests::{at, env_file, hook, state};
use super::*;

/// `x` with a commit of its own: on origin and, `local`, here too; it tracks nothing.
fn with_branch(name: &str, local: bool) -> Option<Repo> {
    let repo = Repo::new(name)?;
    let theirs = repo.worktree("theirs", "x");
    repo.commit(&theirs, "x.txt", "x");
    repo.run(
        &repo.root,
        &["worktree", "remove", theirs.to_str().unwrap()],
    );
    repo.run(
        &repo.root,
        &["update-ref", "refs/remotes/origin/x", "refs/heads/x"],
    );
    repo.run(&repo.root, &["remote", "add", "origin", "/nowhere"]);
    if !local {
        repo.run(&repo.root, &["update-ref", "-d", "refs/heads/x"]);
    }
    Some(repo)
}

fn go(repo: &Repo, on: &On) -> Result<Made, NotMade> {
    make_on(&repo.git, &repo.root, on, &at(repo, "x"))
}

fn settings(repo: &Repo) -> String {
    let get = ["config", "--get-regexp", "^branch\\."];
    run_git(&repo.git, &repo.root, &get).unwrap_or_default()
}

/// A checkout of `x` that fails half way.
fn no_checkout(repo: &Repo) {
    fs::write(repo.root.join(".git/info/attributes"), "x.txt filter=no\n").unwrap();
    repo.run(&repo.root, &["config", "filter.no.smudge", "false"]);
    repo.run(&repo.root, &["config", "filter.no.required", "true"]);
}

#[test]
fn a_local_branch_gets_one_and_stays_as_it_is() {
    let Some(repo) = with_branch("on-local", true) else {
        return;
    };
    env_file(&repo, 0o600);
    let merge = "refs/heads/elsewhere";
    repo.run(&repo.root, &["config", "branch.x.merge", merge]);
    let (refs, set) = (repo.run(&repo.root, &["for-each-ref"]), settings(&repo));
    // Beside a tag of the same name on another commit.
    repo.run(&repo.root, &["tag", "x", "main"]);
    let made = go(&repo, &On::Local("x")).unwrap();
    assert_eq!(made.at, repo.listed(&at(&repo, "x")));
    assert_eq!(made.at.branch.as_deref(), Some("x"));
    assert!(made.at.path.join("x.txt").exists());
    // It doesn't ignore the file: a secret there would go in with the next `git add`.
    assert_eq!(made.left_out, [PathBuf::from(".env")]);
    repo.run(&repo.root, &["tag", "-d", "x"]);
    assert_eq!(repo.run(&repo.root, &["for-each-ref"]), refs);
    assert_eq!(settings(&repo), set);
}

#[test]
fn origin_s_gets_a_local_twin_that_tracks_it() {
    let Some(repo) = with_branch("on-origin", false) else {
        return;
    };
    let made = go(&repo, &On::Origin("x")).unwrap();
    assert_eq!(made.at.branch.as_deref(), Some("x"));
    let origins = repo.run(&repo.root, &["rev-parse", "refs/remotes/origin/x"]);
    assert_eq!(made.at.head, origins);
    assert_eq!(
        settings(&repo),
        "branch.x.remote origin\nbranch.x.merge refs/heads/x\n"
    );
}

/// The copies come from the main folder, for a branch that ignores them.
#[test]
fn both_get_the_listed_files() {
    let Some(repo) = Repo::new("on-copies") else {
        return;
    };
    env_file(&repo, 0o600);
    repo.run(&repo.root, &["branch", "here"]);
    repo.run(
        &repo.root,
        &["update-ref", "refs/remotes/origin/there", "main"],
    );
    for (name, on) in [("here", On::Local("here")), ("there", On::Origin("there"))] {
        let made = make_on(&repo.git, &repo.root, &on, &at(&repo, name)).unwrap();
        assert!(made.at.path.join(".env").exists(), "{name}");
    }
}

#[test]
fn a_branch_checked_out_elsewhere_is_git_s_to_refuse() {
    let Some(repo) = with_branch("on-elsewhere", true) else {
        return;
    };
    let other = repo.base.join("other");
    let add = ["worktree", "add", "-q", other.to_str().unwrap(), "x"];
    repo.run(&repo.root, &add);
    let before = state(&repo);
    let NotMade::Git(words) = go(&repo, &On::Local("x")).unwrap_err() else {
        panic!("git's own words");
    };
    assert!(words.contains("already"), "{words}");
    assert_eq!(state(&repo), before);
}

#[test]
fn a_place_taken_meanwhile_is_said() {
    let Some(repo) = with_branch("on-place", true) else {
        return;
    };
    fs::create_dir_all(at(&repo, "x")).unwrap();
    fs::write(at(&repo, "x").join("mine"), "x").unwrap();
    let before = state(&repo);
    let no = go(&repo, &On::Local("x"));
    assert_eq!(no, Err(NotMade::Name(BadName::Folder)));
    assert_eq!(state(&repo), before);
}

#[test]
fn one_that_is_gone_is_said() {
    let Some(repo) = with_branch("on-gone", true) else {
        return;
    };
    for on in [On::Local("old"), On::Origin("old")] {
        let no = go(&repo, &on);
        assert_eq!(no, Err(NotMade::Git("old is there no more".into())));
    }
    // One with the name came here meanwhile.
    let no = go(&repo, &On::Origin("x"));
    assert_eq!(no, Err(NotMade::Name(BadName::Branch)));
}

#[test]
fn a_branch_from_before_stays() {
    let Some(repo) = with_branch("on-before", true) else {
        return;
    };
    repo.run(&repo.root, &["config", "branch.x.remote", "origin"]);
    let before = (state(&repo), settings(&repo));
    no_checkout(&repo);
    assert!(matches!(go(&repo, &On::Local("x")), Err(NotMade::Git(_))));
    assert_eq!((state(&repo), settings(&repo)), before, "no checkout");
    assert!(!at(&repo, "x").exists());

    let Some(repo) = Repo::new("on-before-copy") else {
        return;
    };
    env_file(&repo, 0o000);
    repo.run(&repo.root, &["branch", "x"]);
    repo.run(&repo.root, &["config", "branch.x.remote", "origin"]);
    let before = (state(&repo), settings(&repo));
    let no = go(&repo, &On::Local("x"));
    assert!(matches!(no, Err(NotMade::Copy { .. })), "{no:?}");
    assert_eq!((state(&repo), settings(&repo)), before, "no copy");
    assert!(!at(&repo, "x").exists());
}

#[test]
fn only_the_twin_it_made_goes() {
    let Some(repo) = with_branch("on-twin", false) else {
        return;
    };
    let before = (state(&repo), settings(&repo));
    no_checkout(&repo);
    assert!(matches!(go(&repo, &On::Origin("x")), Err(NotMade::Git(_))));
    assert_eq!((state(&repo), settings(&repo)), before, "no checkout");
    assert!(!at(&repo, "x").exists());

    let Some(repo) = Repo::new("on-twin-copy") else {
        return;
    };
    env_file(&repo, 0o000);
    let twin = ["update-ref", "refs/remotes/origin/x", "main"];
    repo.run(&repo.root, &twin);
    let before = (state(&repo), settings(&repo));
    let no = go(&repo, &On::Origin("x"));
    assert!(matches!(no, Err(NotMade::Copy { .. })), "{no:?}");
    assert_eq!((state(&repo), settings(&repo)), before, "no copy");
}

/// A hook committed on it: the twin isn't where this attempt put it, so it stays, tracking as it did, and is told.
#[test]
fn a_twin_that_moved_stays() {
    let Some(repo) = Repo::new("on-moved") else {
        return;
    };
    env_file(&repo, 0o000);
    let twin = ["update-ref", "refs/remotes/origin/x", "main"];
    repo.run(&repo.root, &twin);
    let me = "-c user.name=t -c user.email=t@t -c commit.gpgsign=false";
    hook(&repo, &format!("git {me} commit -q --allow-empty -m work"));
    let left = NotMade::Left {
        path: None,
        why: ".env couldn't be copied: permission denied".into(),
    };
    assert_eq!(go(&repo, &On::Origin("x")), Err(left));
    assert!(!at(&repo, "x").exists());
    assert!(repo.has_ref("refs/heads/x"));
    assert!(settings(&repo).contains("branch.x.remote origin"));
}
