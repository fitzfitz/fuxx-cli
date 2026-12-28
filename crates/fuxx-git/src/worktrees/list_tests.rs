use std::fs;

use super::super::repo_tests::Repo;
use super::*;

const HEAD: &str = "1111111111111111111111111111111111111111";

fn listed(path: &str, branch: Option<&str>, main: bool, lock: Option<&str>) -> Listed {
    Listed {
        path: path.into(),
        head: HEAD.into(),
        branch: branch.map(Into::into),
        main,
        lock: lock.map(Into::into),
    }
}

#[test]
fn locks_and_detached_read() {
    let text = format!(
        "worktree /r/app\nHEAD {HEAD}\nbranch refs/heads/main\n\n\
         worktree /r/a\nHEAD {HEAD}\nbranch refs/heads/a\nlocked\n\n\
         worktree /r/b\nHEAD {HEAD}\ndetached\nlocked claude session b (pid 7 start Mon Dec 28 09:37:21 2026)\n\n"
    );
    assert_eq!(
        parse_list(&text).worktrees,
        [
            listed("/r/app", Some("main"), true, None),
            listed("/r/a", Some("a"), false, Some("")),
            listed(
                "/r/b",
                None,
                false,
                Some("claude session b (pid 7 start Mon Dec 28 09:37:21 2026)")
            ),
        ]
    );
    assert!(parse_list("").worktrees.is_empty());
}

#[test]
fn odd_names_read_whole() {
    let text = format!(
        "worktree /r/my app\nHEAD {HEAD}\nbranch refs/heads/main\n\n\
         worktree /r/my app/a b\nHEAD {HEAD}\nbranch refs/heads/feat/x/y\n\n"
    );
    assert_eq!(
        parse_list(&text).worktrees,
        [
            listed("/r/my app", Some("main"), true, None),
            listed("/r/my app/a b", Some("feat/x/y"), false, None),
        ]
    );
}

/// A bare repository has no main folder: its linked worktrees are none of them "main".
#[test]
fn a_bare_main_is_left_out() {
    let text = format!(
        "worktree /r/app.git\nbare\n\nworktree /r/a\nHEAD {HEAD}\nbranch refs/heads/a\n\n\
         worktree /r/gone\nHEAD {HEAD}\nbranch refs/heads/gone\nprunable gitdir file points to non-existent location\n\n"
    );
    assert_eq!(
        parse_list(&text).worktrees,
        [listed("/r/a", Some("a"), false, None)]
    );
}

/// The repository's own folder is known even where no working folder is there: git is asked in it.
#[test]
fn a_bare_repository_is_home() {
    let text =
        format!("worktree /r/app.git\nbare\n\nworktree /r/a\nHEAD {HEAD}\nbranch refs/heads/a\n\n");
    assert_eq!(parse_list(&text).home, Path::new("/r/app.git"));
}

/// In a submodule, and with a git folder kept elsewhere, git names its own folder as the main one. Nobody works there.
#[test]
fn a_git_folder_is_no_working_folder() {
    let Some(repo) = Repo::new("list-submodule") else {
        return;
    };
    let lib = repo.other("lib");
    let add = ["submodule", "--quiet", "add", lib.to_str().unwrap(), "lib"];
    repo.run(&repo.root, &add);
    let sub = repo.root.join("lib");
    let linked = repo.base.join("sub-wt");
    let add = ["worktree", "add", "-q", "-b", "x", linked.to_str().unwrap()];
    repo.run(&sub, &add);
    for from in [&sub, &linked] {
        let found = list(&repo.git, from).unwrap();
        let at: Vec<_> = found.worktrees.iter().map(|l| (&l.path, l.main)).collect();
        assert_eq!(at, [(&sub, true), (&linked, false)]);
        assert_eq!(found.home, repo.root.join(".git/modules/lib"));
    }

    let apart = repo.base.join("apart");
    let git_dir = repo.base.join("elsewhere");
    let init = ["init", "-q", "-b", "main", "--separate-git-dir"];
    fs::create_dir(&apart).unwrap();
    repo.run(&apart, &[&init[..], &[git_dir.to_str().unwrap()]].concat());
    repo.commit(&apart, "a.txt", "first");
    let found = list(&repo.git, &apart).unwrap();
    assert_eq!(found.worktrees[0].path, apart);
    // From a linked one git can't say where it is: it is left out.
    let linked = repo.base.join("apart-wt");
    let add = ["worktree", "add", "-q", "-b", "x", linked.to_str().unwrap()];
    repo.run(&apart, &add);
    let found = list(&repo.git, &linked).unwrap();
    let at: Vec<_> = found.worktrees.iter().map(|l| &l.path).collect();
    assert_eq!(at, [&linked]);
}
