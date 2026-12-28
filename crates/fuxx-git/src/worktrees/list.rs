//! `git worktree list` read whole: the main folder, the linked worktrees, their commits and locks.
//!
//! Must not: decide anything about a worktree (`judge`).

use std::path::{Path, PathBuf};

use crate::run::run_git;

/// One working folder of a repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub path: PathBuf,
    /// Its commit, whole (all zeros: none yet).
    pub head: String,
    /// None when detached.
    pub branch: Option<String>,
    /// The repository's own folder, not a linked one.
    pub main: bool,
    /// Locked, with the reason git keeps ("": none was given).
    pub lock: Option<String>,
}

impl Listed {
    /// Whether it has a commit at all (a branch just made with `--orphan` has none).
    pub(super) fn has_commit(&self) -> bool {
        self.head.bytes().any(|b| b != b'0')
    }
}

/// A repository's working folders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// Where git can always be asked: the main folder, else the repository's own (bare, a submodule's). No delete takes
    /// it away.
    pub home: PathBuf,
    /// The main one first, where there is one.
    pub worktrees: Vec<Listed>,
}

/// `git worktree list --porcelain`'s text. The first is the main folder; a bare repository has none.
/// One whose folder is gone (`prunable`) is left out.
pub fn parse_list(porcelain: &str) -> Listing {
    let mut all = Listing::default();
    for (i, block) in porcelain.split("\n\n").enumerate() {
        let mut at = Listed {
            path: PathBuf::new(),
            head: String::new(),
            branch: None,
            main: i == 0,
            lock: None,
        };
        let mut left_out = false;
        for line in block.lines() {
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            match word {
                "worktree" => at.path = PathBuf::from(rest),
                "HEAD" => at.head = rest.to_string(),
                "branch" => {
                    let name = rest.strip_prefix("refs/heads/").unwrap_or(rest);
                    at.branch = Some(name.to_string());
                }
                "locked" => at.lock = Some(rest.to_string()),
                "bare" | "prunable" => left_out = true,
                _ => {}
            }
        }
        if at.main {
            all.home = at.path.clone();
        }
        if !left_out && !at.path.as_os_str().is_empty() {
            all.worktrees.push(at);
        }
    }
    all
}

/// The working folders of `dir`'s repository, the main one first; none when git fails.
pub fn list(git: &Path, dir: &Path) -> Option<Listing> {
    let mut found = parse_list(&run_git(git, dir, &["worktree", "list", "--porcelain"])?);
    if let Some(i) = found.worktrees.iter().position(|l| l.main)
        && !found.worktrees[i].path.join(".git").exists()
    {
        match working_folder(git, dir, &found) {
            Some(path) => found.worktrees[i].path = path,
            None => drop(found.worktrees.remove(i)),
        }
    }
    Some(found)
}

/// The main folder of a repository whose own folder is elsewhere (a submodule's, `--separate-git-dir`): git lists that
/// one instead. None: git can't say from `dir`.
fn working_folder(git: &Path, dir: &Path, found: &Listing) -> Option<PathBuf> {
    let top = |at: &Path| {
        let said = run_git(git, at, &["rev-parse", "--show-toplevel"])?;
        Some(PathBuf::from(said.trim_end_matches('\n')))
    };
    top(&found.home)
        .or_else(|| top(dir))
        .filter(|path| found.worktrees.iter().all(|l| l.path != *path))
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
