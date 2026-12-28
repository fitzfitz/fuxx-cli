//! What one worktree holds that the default branch doesn't: files not committed, commits, and (with no
//! branch) commits nothing else holds. Blocking, read-only.
//!
//! Must not: guess. No answer from git is none at all, never "nothing there".

use std::collections::HashSet;
use std::path::Path;
use std::time::SystemTime;

use super::Listed;
use crate::commit::paused;
use crate::run::run_git;
use crate::status::{ChangeList, changes};
use crate::sync::origin_default;

/// Most commits `Holds::commits` names.
const COMMITS_MAX: &str = "20";

/// The default branch: its short name (`main`), and the refs that count as it (origin's, the local one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base {
    pub name: String,
    pub refs: Vec<String>,
}

/// A commit's short hash and first line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub hash: String,
    pub subject: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Holds {
    pub changes: ChangeList,
    /// Commits no `Base` ref has; none: no `Base` is known.
    pub ahead: Option<u32>,
    /// The newest of them.
    pub commits: Vec<Line>,
    /// No branch, and a commit no branch, tag or remote has.
    pub orphans: bool,
    /// What is half done there: a merge, a rebase, a cherry-pick or a revert.
    pub paused: Option<&'static str>,
    /// When it last changed: its HEAD moved, or a file not committed was written.
    pub touched: Option<SystemTime>,
}

impl Holds {
    /// Files not committed: a file staged and edited again is one.
    pub fn files(&self) -> usize {
        let paths: HashSet<_> = self.changes.entries.iter().map(|c| &c.path).collect();
        paths.len() + self.changes.more
    }
}

/// The default branch of `dir`'s repository: origin's as git knows it, with its local twin when there is
/// one, else a local `main` or `master`; none when there is none of them.
pub fn base(git: &Path, dir: &Path) -> Option<Base> {
    let there = |full: &str| run_git(git, dir, &["rev-parse", "-q", "--verify", full]).is_some();
    if let Some(short) = origin_default(git, dir)
        && let Some(name) = short.strip_prefix("origin/")
    {
        let local = format!("refs/heads/{name}");
        let mut refs = vec![format!("refs/remotes/{short}")];
        refs.extend(there(&local).then_some(local));
        return Some(Base {
            name: name.to_string(),
            refs,
        });
    }
    ["main", "master"].into_iter().find_map(|name| {
        let full = format!("refs/heads/{name}");
        there(&full).then(|| Base {
            name: name.to_string(),
            refs: vec![full],
        })
    })
}

/// What `at` holds; none when git fails or is slow on any of it.
pub fn read(git: &Path, at: &Listed, base: Option<&Base>) -> Option<Holds> {
    let dir = at.path.as_path();
    let changes = changes(git, dir)?;
    let commit = at.has_commit();
    let count = |not: &[&str]| -> Option<u32> {
        let args = [&["rev-list", "--count", "HEAD", "--not"], not].concat();
        run_git(git, dir, &args)?.trim().parse().ok()
    };
    let refs: Vec<&str> = base.map_or(Vec::new(), |b| b.refs.iter().map(String::as_str).collect());
    let ahead = match base {
        None => None,
        Some(_) if !commit => Some(0),
        Some(_) => Some(count(&refs)?),
    };
    let commits = match ahead {
        None | Some(0) => Vec::new(),
        Some(_) => {
            let head = [
                "log",
                "--format=%h%x00%s",
                "-n",
                COMMITS_MAX,
                "HEAD",
                "--not",
            ];
            lines(&run_git(git, dir, &[&head[..], &refs].concat())?)
        }
    };
    let orphans =
        at.branch.is_none() && commit && count(&["--branches", "--tags", "--remotes"])? > 0;
    let touched = touched(git, dir, &changes);
    Some(Holds {
        changes,
        ahead,
        commits,
        orphans,
        paused: paused(git, dir)?,
        touched,
    })
}

fn lines(log: &str) -> Vec<Line> {
    log.lines()
        .filter_map(|l| l.split_once('\0'))
        .map(|(hash, subject)| Line {
            hash: hash.to_string(),
            subject: subject.to_string(),
        })
        .collect()
}

fn touched(git: &Path, dir: &Path, changes: &ChangeList) -> Option<SystemTime> {
    let log = run_git(git, dir, &["rev-parse", "--git-path", "logs/HEAD"])
        .map(|p| dir.join(p.trim_end_matches('\n')));
    let files = changes.entries.iter().map(|c| dir.join(&c.path));
    log.into_iter()
        .chain(files)
        .filter_map(|p| std::fs::symlink_metadata(p).ok()?.modified().ok())
        .max()
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
