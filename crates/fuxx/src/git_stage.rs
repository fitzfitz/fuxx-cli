//! The Changes tab's file actions (M11v part 2, note 73): stage, unstage and revert, and the
//! words the panel says about them. `run` is blocking (background work).
//!
//! Every path goes after `--` with `--literal-pathspecs` (a name like `-f` or `*` is a file,
//! never an option or a pattern). Revert is the one action that loses work: the panel asks
//! first (`revert_words`, `revert_all_words`).

use crate::branch_sync::refusal;
use crate::git_branch::{FETCH_CAP, run_git, run_git_checked_all};
use crate::git_status::{ChangeList, Counts};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// What to do to which files (paths relative to the repo's top folder).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileWork {
    Stage(Vec<PathBuf>),
    Unstage(Vec<PathBuf>),
    /// `tracked` go back to their staged (else committed) state; `untracked` are deleted.
    Revert {
        tracked: Vec<PathBuf>,
        untracked: Vec<PathBuf>,
    },
}

/// The bar's line while `work` runs.
pub fn working_text(work: &FileWork) -> &'static str {
    match work {
        FileWork::Stage(_) => "Staging\u{2026}",
        FileWork::Unstage(_) => "Unstaging\u{2026}",
        FileWork::Revert { .. } => "Reverting\u{2026}",
    }
}

/// The verb for a failure: `Stage failed: …`.
pub fn verb(work: &FileWork) -> &'static str {
    match work {
        FileWork::Stage(_) => "Stage",
        FileWork::Unstage(_) => "Unstage",
        FileWork::Revert { .. } => "Revert",
    }
}

/// `1 file`, `2 files`.
pub(crate) fn files(n: usize) -> String {
    if n == 1 {
        "1 file".to_string()
    } else {
        format!("{n} files")
    }
}

const NO_UNDO: &str = "This can't be undone.";

/// The dialog's title, body and button for reverting one file: `name`, its unstaged `counts`,
/// `untracked` (a new file: deleted).
pub fn revert_words(name: &str, counts: Counts, untracked: bool) -> (String, String, &'static str) {
    if untracked {
        return (
            format!("Delete {name}?"),
            format!("It's a new file git doesn't know yet: it is deleted. {NO_UNDO}"),
            "Delete",
        );
    }
    let what = match counts {
        Counts::Lines { added, removed: 0 } if added > 0 => format!("Its {added} added line(s)"),
        Counts::Lines { added: 0, removed } if removed > 0 => {
            format!("Its {removed} removed line(s)")
        }
        Counts::Lines { added, removed } if added > 0 => {
            format!("Its {added} added and {removed} removed line(s)")
        }
        _ => "Its changes".to_string(),
    };
    (
        format!("Revert {name}?"),
        format!("{what} since it was last staged or committed are thrown away. {NO_UNDO}"),
        "Revert",
    )
}

/// The dialog's words for reverting every unstaged file: `tracked` go back, `untracked` are
/// deleted.
pub fn revert_all_words(tracked: usize, untracked: usize) -> (String, String, &'static str) {
    let back = format!("{tracked} changed file(s) go back to their last staged or committed state");
    let gone = format!("{untracked} new file(s) are deleted");
    let body = match (tracked, untracked) {
        (0, _) => format!("{gone}. {NO_UNDO}"),
        (_, 0) => format!("{back}. {NO_UNDO}"),
        _ => format!("{back} and {gone}. {NO_UNDO}"),
    };
    (
        format!("Revert {}?", files(tracked + untracked)),
        body,
        "Revert all",
    )
}

/// (files with a staged part, files) in `list`: a file staged and edited again counts once;
/// the files past the list (`more`) count as files.
pub fn staged_summary(list: &ChangeList) -> (usize, usize) {
    let staged: HashSet<&PathBuf> = list
        .entries
        .iter()
        .filter(|c| c.staged)
        .map(|c| &c.path)
        .collect();
    let all: HashSet<&PathBuf> = list.entries.iter().map(|c| &c.path).collect();
    (staged.len(), all.len() + list.more)
}

/// Run `work` at `root`: `Ok` when git did it, else the line saying why it refused.
pub fn run(git: &Path, root: &Path, work: &FileWork) -> Result<(), String> {
    // `head` before `--`, then `paths` (none: nothing to do; `add -A --` alone would stage
    // everything).
    let on = |head: &[&str], paths: &[PathBuf]| -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        let names: Vec<String> = paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let mut args = vec!["--literal-pathspecs"];
        args.extend_from_slice(head);
        args.push("--");
        args.extend(names.iter().map(String::as_str));
        run_git_checked_all(git, root, &args, FETCH_CAP, &[])
            .map(|_| ())
            .map_err(|stderr| refusal(&stderr))
    };
    match work {
        FileWork::Stage(paths) => on(&["add", "-A"], paths),
        FileWork::Unstage(paths) => {
            // Before the first commit there is no HEAD to restore the index from.
            if run_git(git, root, &["rev-parse", "-q", "--verify", "HEAD"]).is_some() {
                on(&["restore", "--staged"], paths)
            } else {
                on(&["rm", "--cached", "-q", "-r"], paths)
            }
        }
        FileWork::Revert { tracked, untracked } => {
            on(&["restore", "--worktree"], tracked)?;
            on(&["clean", "-f", "-q"], untracked)
        }
    }
}

#[cfg(test)]
#[path = "git_stage_tests.rs"]
mod tests;
