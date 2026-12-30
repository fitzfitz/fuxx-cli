//! The branches git is in the middle of something with, in any worktree: being rebased (those stacked in the same rebase
//! too) or bisected. git lists such a worktree as on no branch, and its plain delete takes the branch.
//!
//! Must not: change anything.

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::run::run_git;

/// Where git writes their names, in a worktree's own git folder.
const SIGNS: [&str; 4] = [
    "rebase-merge/head-name",
    "rebase-apply/head-name",
    "rebase-merge/update-refs",
    "BISECT_START",
];

/// Their names; none: git or the disk gave no answer.
pub fn held(git: &Path, root: &Path) -> Option<HashSet<String>> {
    let common = run_git(git, root, &["rev-parse", "--git-common-dir"])?;
    let common = root.join(common.trim_end_matches('\n'));
    let mut found = HashSet::new();
    // Read from the disk and not through each worktree: one's folder may be gone.
    for dir in std::iter::once(common.clone()).chain(linked(&common)?) {
        for sign in SIGNS {
            match std::fs::read(dir.join(sign)) {
                Ok(text) => found.extend(branches(&String::from_utf8_lossy(&text), sign)),
                Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {}
                Err(_) => return None,
            }
        }
    }
    Some(found)
}

/// Each linked worktree's own git folder.
fn linked(common: &Path) -> Option<Vec<PathBuf>> {
    match std::fs::read_dir(common.join("worktrees")) {
        Ok(all) => all.map(|e| Some(e.ok()?.path())).collect(),
        Err(e) if e.kind() == ErrorKind::NotFound => Some(Vec::new()),
        Err(_) => None,
    }
}

/// The branches named in `sign`'s text: whole refs, but for a bisect, which says the bare name (or a commit).
fn branches(text: &str, sign: &str) -> Vec<String> {
    let bare = sign == "BISECT_START";
    let name = |line: &str| match line.strip_prefix("refs/heads/") {
        Some(name) => Some(name.to_string()),
        None => (bare && !line.is_empty()).then(|| line.to_string()),
    };
    text.lines().filter_map(|l| name(l.trim())).collect()
}
