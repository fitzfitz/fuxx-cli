//! Which project a folder in a linked worktree belongs to, read from the worktree's `.git` file: no git is run, so it is
//! quick enough to ask before the first frame.
//!
//! Must not: run git, or take a submodule or a bare repository's worktree for a project's.

use std::path::{Component, Path, PathBuf};

/// A folder in a linked worktree: the project's main folder, and the worktree's own top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    pub main: PathBuf,
    pub worktree: PathBuf,
}

/// The linked worktree `dir` is in. None in a main folder, a submodule, a bare repository's worktree, or no repository.
pub fn home_of(dir: &Path) -> Option<Home> {
    let mut up = dir.ancestors().filter(|p| !p.as_os_str().is_empty());
    let (top, git) = up.find_map(|top| {
        let git = top.join(".git");
        git.exists().then_some((top, git))
    })?;
    if !git.is_file() {
        return None;
    }
    let said = std::fs::read_to_string(git).ok()?;
    let own = plain(&top.join(said.strip_prefix("gitdir:")?.trim()));
    // `<main>/.git/worktrees/<name>`
    let list = own.parent().filter(|p| p.ends_with(".git/worktrees"))?;
    Some(Home {
        main: list.parent()?.parent()?.to_path_buf(),
        worktree: top.to_path_buf(),
    })
}

/// `path` without its `.` and `..`, by its words alone.
fn plain(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

#[cfg(test)]
#[path = "home_tests.rs"]
mod tests;
