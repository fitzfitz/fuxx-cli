//! The Changes tab's commit (M11aq, note 92): commit the staged files, say what stops a commit
//! (a merge or rebase in progress), and the staged diff an agent writes the message from (✦),
//! without files that look like secrets. Blocking: background work.
//!
//! Never `--no-verify`, `--amend` or force: a hook that refuses is the commit refused, its output
//! kept for you.

use std::path::Path;
use std::time::Duration;

use crate::run::{run_git, run_git_bytes};
use fuxx_base::proc::{Ran, run_capped_streams};

/// The most of the staged diff an agent is sent (✦).
pub const DIFF_CAP: usize = 24 * 1024;
/// How long a commit may take: its hooks may lint or test.
const COMMIT_CAP: Duration = Duration::from_secs(600);

/// Commit the staged files with `message` (one argument: quotes, newlines, a leading `-` are
/// kept as written). Err: git's whole output (a hook's log, or why there was nothing to commit).
pub fn commit(git: &Path, root: &Path, message: &str) -> Result<(), String> {
    let mut command = std::process::Command::new(git);
    command
        .arg("-C")
        .arg(root)
        .args(["commit", "-m", message])
        .env("GIT_TERMINAL_PROMPT", "0");
    match run_capped_streams(command, None, COMMIT_CAP, true) {
        Ran::Exited(Some(0), _) => Ok(()),
        // A hook writes to stderr (git sends its stdout there too); "nothing to commit" comes on
        // stdout: both, as they came.
        Ran::Exited(_, (out, err)) => {
            let said = [err, out]
                .iter()
                .map(|b| String::from_utf8_lossy(b).trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            Err(if said.is_empty() {
                "git failed".into()
            } else {
                said
            })
        }
        Ran::TimedOut => Err("the commit took too long (its hooks ran past 10 minutes)".into()),
        Ran::Failed => Err("git could not run".into()),
    }
}

/// `commit`, refused first (nothing run) when a merge, rebase, cherry-pick or revert is in
/// progress — checked at the commit itself, as one may have started since the panel looked (the
/// review's Important 2).
pub fn commit_checked(git: &Path, root: &Path, message: &str) -> Result<(), String> {
    match in_progress(git, root) {
        Some(what) => Err(format!("Finish {what} first")),
        None => commit(git, root, message),
    }
}

/// What stops a commit now: a merge, rebase, cherry-pick or revert in progress (its name).
pub fn in_progress(git: &Path, root: &Path) -> Option<&'static str> {
    paused(git, root).flatten()
}

/// `in_progress`, none at all when git doesn't answer.
pub(crate) fn paused(git: &Path, root: &Path) -> Option<Option<&'static str>> {
    const SIGNS: [(&str, &str); 5] = [
        ("MERGE_HEAD", "a merge"),
        ("rebase-merge", "a rebase"),
        ("rebase-apply", "a rebase"),
        ("CHERRY_PICK_HEAD", "a cherry-pick"),
        ("REVERT_HEAD", "a revert"),
    ];
    let mut args = vec!["rev-parse"];
    args.extend(SIGNS.iter().flat_map(|(name, _)| ["--git-path", name]));
    let paths = run_git(git, root, &args)?;
    let there = paths.lines().zip(SIGNS);
    let found = there.into_iter().find(|(p, _)| root.join(p).exists());
    Some(found.map(|(_, (_, what))| what))
}

/// The staged diff an agent is sent: without files that look like secrets (named in `skipped`),
/// cut at a line end to stay within the cap (`cut`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct StagedDiff {
    pub text: String,
    pub skipped: Vec<String>,
    pub cut: bool,
}

/// The staged diff in `root`, at most `cap` bytes.
pub fn staged_diff(git: &Path, root: &Path, cap: usize) -> Result<StagedDiff, String> {
    let names = run_git(git, root, &["diff", "--cached", "--name-only", "-z"])
        .ok_or("git could not list the staged files")?;
    let (skipped, sent): (Vec<&str>, Vec<&str>) = names
        .split('\0')
        .filter(|n| !n.is_empty())
        .partition(|n| is_secret(n));
    let mut diff = StagedDiff {
        skipped: skipped.iter().map(|s| s.to_string()).collect(),
        ..StagedDiff::default()
    };
    if sent.is_empty() {
        return Ok(diff);
    }
    let mut args = vec![
        "--literal-pathspecs",
        "diff",
        "--cached",
        "--no-color",
        "--no-ext-diff",
        "--",
    ];
    args.extend(sent);
    let text = run_git_bytes(git, root, &args)
        .success()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .ok_or("git could not read the staged changes")?;
    let (kept, cut) = cut_at_line(&text, cap);
    diff.text = kept.to_string();
    diff.cut = cut;
    Ok(diff)
}

/// `text` within `cap` bytes, cut after its last line end there (and whether it was cut). Found
/// on bytes: a `\n` byte is always a character boundary, so a multibyte character at the cap
/// never splits (the review's Critical: slicing at the cap panicked).
pub fn cut_at_line(text: &str, cap: usize) -> (&str, bool) {
    if text.len() <= cap {
        return (text, false);
    }
    let end = text.as_bytes()[..cap]
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |i| i + 1);
    (&text[..end], true)
}

/// Whether `path` looks like a file of secrets (never sent to an agent).
pub fn is_secret(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    name.starts_with(".env")
        || ["id_rsa", "id_ed25519", "id_ecdsa", "id_dsa"]
            .iter()
            .any(|key| name.starts_with(key))
        || [".pem", ".key", ".p12", ".pfx"]
            .iter()
            .any(|ext| name.ends_with(ext))
        || name.contains("secret")
        || name.contains("credential")
}

#[cfg(test)]
#[path = "commit_tests.rs"]
mod tests;
