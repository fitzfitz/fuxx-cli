use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

const PORCELAIN: &str = "worktree /r/main
HEAD 1111111111111111111111111111111111111111
branch refs/heads/main

worktree /r/feature-x
HEAD 2222222222222222222222222222222222222222
branch refs/heads/feature-x

worktree /r/probe
HEAD 3333333333333333333333333333333333333333
detached

worktree /r/gone
HEAD 4444444444444444444444444444444444444444
branch refs/heads/gone
prunable gitdir file points to non-existent location

";

#[test]
fn parse_worktrees_skips_the_main() {
    let found = parse_worktrees(PORCELAIN);
    assert_eq!(
        found,
        [
            Worktree {
                path: PathBuf::from("/r/feature-x"),
                branch: Some("feature-x".into()),
            },
            Worktree {
                path: PathBuf::from("/r/probe"),
                branch: None,
            },
        ]
    );
    assert!(parse_worktrees("").is_empty());
}

fn git_in(git: &Path, dir: &Path, args: &[&str]) {
    let out = Command::new(git)
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A real repository with a linked worktree: listed, and "changes" once a file in it is new.
#[test]
fn a_real_worktree_is_listed_with_changes() {
    let Some(git) = crate::run::find_git() else {
        return;
    };
    let base = fuxx_base::test_temp::dir("fuxx-git-worktrees");
    let _ = fs::remove_dir_all(&base);
    let root = base.join("repo");
    fs::create_dir_all(&root).unwrap();
    git_in(&git, &root, &["init", "-q", "-b", "main"]);
    for (k, v) in [
        ("user.name", "t"),
        ("user.email", "t@t"),
        ("commit.gpgsign", "false"),
    ] {
        git_in(&git, &root, &["config", k, v]);
    }
    fs::write(root.join("a.txt"), "1\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "first"]);
    let wt = base.join("wt");
    git_in(
        &git,
        &root,
        &["worktree", "add", "-q", "-b", "wt", wt.to_str().unwrap()],
    );
    let found = worktrees(&git, &root).expect("listed");
    let real = |p: &Path| fs::canonicalize(p).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(real(&found[0].path), real(&wt));
    assert_eq!(found[0].branch.as_deref(), Some("wt"));
    assert_eq!(has_changes(&git, &wt), Some(false));
    // From inside the linked worktree, the project is still the main one.
    assert_eq!(
        main_worktree(&git, &wt).map(|p| real(&p)),
        Some(real(&root))
    );
    assert_eq!(
        main_worktree(&git, &root).map(|p| real(&p)),
        Some(real(&root))
    );
    fs::write(wt.join("new.txt"), "x\n").unwrap();
    assert_eq!(has_changes(&git, &wt), Some(true));
    let _ = fs::remove_dir_all(&base);
}

/// A worktree whose folder is gone (`prunable`) isn't listed: nothing to measure or show.
#[test]
fn a_prunable_worktree_is_left_out() {
    let found = parse_worktrees(PORCELAIN);
    assert!(
        found.iter().all(|w| w.path != Path::new("/r/gone")),
        "{found:?}"
    );
}
