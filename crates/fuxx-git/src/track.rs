//! A local branch that tracks origin's, made and taken back. Used by a switch to one of origin's branches, and by a
//! worktree on one.
//!
//! Must not: touch a work tree, or delete a branch that isn't where it was made.

use std::path::Path;

use crate::run::{SWITCH_CAP, run_git, run_git_checked};

/// The branch `track` made, and what takes it back.
#[derive(Debug)]
pub(crate) struct Tracking {
    name: String,
    /// The commit it was made at.
    pub(crate) made_at: String,
    /// The upstream keys written, each with its value from before.
    written: Vec<(String, Option<String>)>,
}

/// Makes local branch `name` at origin's, tracking it, as `--track` would, by commands that never touch the tree:
/// `branch --no-track <name> refs/remotes/origin/<name>` (which refuses cleanly if a local branch has the name, or
/// clashes with it as a folder: `feature` against `feature/x`), then its upstream (`branch.<name>.remote` = origin,
/// `branch.<name>.merge` = `refs/heads/<name>`), which works whatever origin's fetch refspecs are. All of it, or
/// nothing.
pub(crate) fn track(git: &Path, root: &Path, name: &str) -> Result<Tracking, String> {
    let local = format!("refs/heads/{name}");
    let remote = format!("refs/remotes/origin/{name}");
    let branch = ["branch", "--no-track", name, &remote];
    run_git_checked(git, root, &branch, SWITCH_CAP, &[])?;
    let made_at = run_git(git, root, &["rev-parse", "--verify", "-q", &local]);
    let made_at = made_at.ok_or("git could not read the branch it made")?;
    let mut made = Tracking {
        name: name.to_string(),
        made_at: made_at.trim().to_string(),
        written: Vec::new(),
    };
    for (key, value) in [("remote", "origin"), ("merge", local.as_str())] {
        let key = format!("branch.{name}.{key}");
        let before = run_git(git, root, &["config", "--get", &key]).map(|v| v.trim().to_string());
        match run_git_checked(git, root, &["config", &key, value], SWITCH_CAP, &[]) {
            Ok(_) => made.written.push((key, before)),
            Err(e) => {
                made.undo(git, root);
                return Err(e);
            }
        }
    }
    Ok(made)
}

impl Tracking {
    /// Takes the branch back, and its upstream keys to their values from before, while it is still where it was made and
    /// `root`'s HEAD isn't on it. Whether it went; one that stays keeps its upstream.
    pub(crate) fn undo(&self, git: &Path, root: &Path) -> bool {
        let local = format!("refs/heads/{}", self.name);
        let on_it = run_git(git, root, &["symbolic-ref", "-q", "HEAD"])
            .is_some_and(|head| head.trim() == local);
        if on_it || !delete_ref(git, root, &self.name, &self.made_at) {
            return false;
        }
        for (key, before) in self.written.iter().rev() {
            let args: Vec<&str> = match before {
                Some(value) => vec!["config", key, value],
                None => vec!["config", "--unset", key],
            };
            let _ = run_git_checked(git, root, &args, SWITCH_CAP, &[]);
        }
        true
    }
}

/// Deletes branch `name` if it still points at `head` (git checks that in the same step), never one it is only another
/// name for. Whether it went.
pub(crate) fn delete_ref(git: &Path, home: &Path, name: &str, head: &str) -> bool {
    let full = format!("refs/heads/{name}");
    let args = ["update-ref", "--no-deref", "-d", &full, head];
    run_git_checked(git, home, &args, SWITCH_CAP, &[]).is_ok()
}
