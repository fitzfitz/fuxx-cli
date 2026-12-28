use std::fs;
use std::path::{Path, PathBuf};

use super::super::repo_tests::Repo;
use super::*;

#[test]
fn a_worktree_s_project_is_its_main_folder() {
    let Some(repo) = Repo::new("home") else {
        return;
    };
    let at = repo.worktree("with a space", "feature/x");
    let home = Some(Home {
        main: repo.root.clone(),
        worktree: at.clone(),
    });
    assert_eq!(home_of(&at), home);
    let deep = at.join("src/deep");
    fs::create_dir_all(&deep).unwrap();
    assert_eq!(home_of(&deep), home, "from inside");
    // One inside the project (`.fuxx/worktrees/x`) is found before the project's own `.git`.
    let inside = repo.worktree("repo/.fuxx/worktrees/y", "y");
    assert_eq!(home_of(&inside).unwrap().worktree, inside);

    // Another repository inside a worktree is its own.
    let other = at.join("vendor/lib");
    fs::create_dir_all(&other).unwrap();
    repo.run(&other, &["init", "-q"]);
    assert_eq!(home_of(&other), None);

    assert_eq!(home_of(&repo.root), None, "the main folder itself");
    assert_eq!(home_of(&repo.base), None, "no repository");
    assert_eq!(home_of(&repo.base.join("gone")), None);
}

/// A folder whose `.git` file says `line`.
fn with_file(name: &str, line: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-git-home-{name}"));
    let at = dir.join("wt");
    fs::create_dir_all(&at).unwrap();
    fs::write(at.join(".git"), line).unwrap();
    at
}

/// As `git worktree add --relative-paths` writes it.
#[test]
fn a_relative_gitdir_is_followed() {
    let at = with_file("relative", "gitdir: ../app/.git/worktrees/wt\n");
    let main = at.parent().unwrap().join("app");
    assert_eq!(home_of(&at).map(|h| h.main), Some(main));
}

#[test]
fn a_submodule_is_its_own_project() {
    let at = with_file("submodule", "gitdir: ../.git/modules/lib\n");
    assert_eq!(home_of(&at), None);
    let odd = with_file("modules", "gitdir: ../.git/modules/worktrees/lib\n");
    assert_eq!(home_of(&odd), None);
}

#[test]
fn a_bare_repository_s_worktree_has_no_main_folder() {
    let at = with_file("bare", "gitdir: /srv/app.git/worktrees/wt\n");
    assert_eq!(home_of(&at), None);
}

#[test]
fn a_file_that_says_nothing_known_is_no_worktree() {
    for line in [
        "",
        "gitdir:",
        "hello",
        "gitdir: /.git",
        "gitdir: ../../../../../../../../../..",
    ] {
        assert_eq!(home_of(&with_file("odd", line)), None, "{line}");
    }
    assert_eq!(home_of(Path::new("")), None);
}
