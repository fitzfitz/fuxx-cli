use std::fs;
use std::path::PathBuf;

use super::super::make::FOLDER;
use super::super::repo_tests::Repo;
use super::*;

fn free(repo: &Repo, branch: &str) -> String {
    let at = spot(&repo.git, &repo.root, branch).unwrap();
    let folder = repo.root.join(FOLDER);
    at.strip_prefix(folder).unwrap().display().to_string()
}

fn there(repo: &Repo, rel: &str) -> PathBuf {
    repo.root.join(FOLDER).join(rel)
}

/// A worktree at `rel`, on a new branch `branch`.
fn worktree(repo: &Repo, rel: &str, branch: &str) -> PathBuf {
    let at = there(repo, rel);
    let add = ["worktree", "add", "-q", "-b", branch, at.to_str().unwrap()];
    repo.run(&repo.root, &add);
    at
}

#[test]
fn a_free_folder_is_the_branch_s_name() {
    let Some(repo) = Repo::new("spot-free") else {
        return;
    };
    assert_eq!(free(&repo, "feat/x"), "feat/x");
    fs::create_dir_all(there(&repo, "feat/x")).unwrap();
    assert_eq!(free(&repo, "feat/x"), "feat/x", "an empty one is free");
}

#[test]
fn a_taken_one_gets_the_next_number() {
    let Some(repo) = Repo::new("spot-next") else {
        return;
    };
    fs::create_dir_all(there(&repo, "feat")).unwrap();
    fs::write(there(&repo, "feat/x"), "mine").unwrap();
    assert_eq!(free(&repo, "feat/x"), "feat/x-2");
    fs::create_dir_all(there(&repo, "feat/x-2")).unwrap();
    fs::write(there(&repo, "feat/x-2/mine"), "mine").unwrap();
    assert_eq!(free(&repo, "feat/x"), "feat/x-3");
}

#[test]
fn the_number_goes_on_the_part_in_the_way() {
    let Some(repo) = Repo::new("spot-part") else {
        return;
    };
    let feat = worktree(&repo, "feat", "other");
    assert_eq!(free(&repo, "feat/x"), "feat-2/x");
    assert_eq!(spot(&repo.git, &feat, "a"), Some(there(&repo, "a")));
    fs::write(there(&repo, "file"), "mine").unwrap();
    assert_eq!(free(&repo, "file/x"), "file-2/x");
}

/// git keeps the place of a worktree whose folder is gone, and refuses another there.
#[test]
fn a_folder_that_is_gone_still_has_its_place() {
    let Some(repo) = Repo::new("spot-gone") else {
        return;
    };
    let at = worktree(&repo, "feat", "other");
    fs::remove_dir_all(at).unwrap();
    assert_eq!(free(&repo, "feat"), "feat-2");
}
