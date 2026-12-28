//! git itself (M11b; since Arch 2a only this part): finding this Mac's git (`git_program`, `find_git`),
//! running it with a cap (`run_git*`, through `fuxx_base::proc`), and reading what it says about HEAD
//! (`branch_at`, `parse_head`, `short_sha`). Where each workspace is, and when it is looked up, is
//! `workspace_git`'s.
//!
//! `parse_head`, `short_sha` and `git_program` are pure and tested; `branch_at` runs git.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use fuxx_base::proc::{Ran, RunOptions, run, run_capped_bytes, run_capped_outcome};

/// How long git may take before it is killed (and the branch left unknown).
pub const GIT_CAP: Duration = Duration::from_secs(2);

/// What `git rev-parse --abbrev-ref HEAD` printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    /// `HEAD` itself: no branch is checked out.
    Detached,
}

/// `rev-parse --abbrev-ref HEAD`'s output read: a branch, `HEAD` (detached), or none (empty).
pub fn parse_head(stdout: &str) -> Option<Head> {
    match stdout.trim() {
        "" => None,
        "HEAD" => Some(Head::Detached),
        branch => Some(Head::Branch(branch.to_string())),
    }
}

/// `rev-parse --short HEAD`'s output read: the short sha, or none (empty).
pub fn short_sha(stdout: &str) -> Option<String> {
    let sha = stdout.trim();
    (!sha.is_empty()).then(|| sha.to_string())
}

/// The git to run: the first `git` on `path` (fuxx's PATH), then Homebrew's. macOS's
/// `/usr/bin/git` is a stub that offers to install the developer tools when they aren't there,
/// so it counts only when `developer_git` (their git) exists. None: no git on this Mac.
pub fn git_program(
    path: Option<&OsStr>,
    developer_git: &Path,
    exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    const STUB: &str = "/usr/bin/git";
    let on_path = path.into_iter().flat_map(std::env::split_paths);
    let brew = ["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from);
    on_path
        .chain(brew)
        .map(|dir| dir.join("git"))
        .filter(|git| git != Path::new(STUB) || exists(developer_git))
        .find(|git| exists(git))
}

/// The developer tools' own git, which `/usr/bin/git` runs: the folder `xcode-select` chose,
/// else the Command Line Tools'.
fn developer_git() -> PathBuf {
    let dir = std::fs::read_link("/var/db/xcode_select_link")
        .unwrap_or_else(|_| PathBuf::from("/Library/Developer/CommandLineTools"));
    dir.join("usr/bin/git")
}

/// This Mac's git, or none (see `git_program`).
pub fn find_git() -> Option<PathBuf> {
    let path = std::env::var_os("PATH");
    git_program(path.as_deref(), &developer_git(), |p| p.is_file())
}

/// The branch checked out in `dir`: a detached HEAD gives its short sha; none outside a repo,
/// when git fails, or when it takes longer than `GIT_CAP`.
pub fn branch_at(git: &Path, dir: &Path) -> Option<String> {
    let head = run_git(git, dir, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    match parse_head(&head)? {
        Head::Branch(branch) => Some(branch),
        Head::Detached => short_sha(&run_git(git, dir, &["rev-parse", "--short", "HEAD"])?),
    }
}

/// `git -C dir args…`'s output, if it succeeded within `GIT_CAP`. git never prompts (no
/// terminal, `GIT_TERMINAL_PROMPT=0`) and never takes the index lock (`GIT_OPTIONAL_LOCKS=0`).
pub fn run_git(git: &Path, dir: &Path, args: &[&str]) -> Option<String> {
    run_git_outcome(git, dir, args).success()
}

/// `run_git`, telling what git said (its exit code and output) from a failure or the cap.
pub(crate) fn run_git_outcome(git: &Path, dir: &Path, args: &[&str]) -> Ran {
    run_capped_outcome(git_command(git, dir, args), None, GIT_CAP)
}

/// `run_git_outcome`, with what git printed as bytes, for output that may not be UTF-8 (a
/// diff of a Latin-1 file); the caller decodes it. Paths from porcelain/numstat stay on the
/// strict `run_git`.
pub fn run_git_bytes(git: &Path, dir: &Path, args: &[&str]) -> Ran<Vec<u8>> {
    run_capped_bytes(git_command(git, dir, args), None, GIT_CAP)
}

/// `run_git_outcome` with `input` on git's stdin (`check-ignore --stdin`). Any size: it is
/// written on a thread, within the cap.
pub(crate) fn run_git_stdin_outcome(git: &Path, dir: &Path, args: &[&str], input: &[u8]) -> Ran {
    run_capped_outcome(git_command(git, dir, args), Some(input), GIT_CAP)
}

fn git_command(git: &Path, dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(git);
    command
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0");
    command
}

/// How long `switch` may take. It writes the working tree and the index, and a `git switch`
/// killed half way can leave a half-switched tree and a stale `index.lock`: so the cap is only
/// for a git that has truly hung, never for a big checkout on a slow disk (2 minutes).
pub const SWITCH_CAP: Duration = Duration::from_secs(120);
/// How long a `fetch` may take (the network).
pub const FETCH_CAP: Duration = Duration::from_secs(30);
/// How long git's output may stay open once git has ended (`run_git_hooked`).
const HOOK_GRACE: Duration = Duration::from_secs(1);

/// `git -C dir args…` for a command that changes things (`switch`, `fetch`): like `run_git`
/// (own session, no terminal, never prompts) but without `GIT_OPTIONAL_LOCKS=0` (it writes),
/// with `env` added, and with git's words kept: `Ok(stdout)` on exit 0, else `Err` of the first
/// non-empty line of its stderr; `Err("git timed out")` at `cap` (git and its children are
/// killed); `Err("git could not run")` if it didn't start or its output couldn't be read.
pub(crate) fn run_git_checked(
    git: &Path,
    dir: &Path,
    args: &[&str],
    cap: Duration,
    env: &[(&str, &str)],
) -> Result<String, String> {
    run_git_checked_all(git, dir, args, cap, env).map_err(|err| {
        err.lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("git failed")
            .to_string()
    })
}

/// `run_git_checked`, but a refusal is all of git's stderr (the Changes bar picks the line that
/// says why, M11v: a pull prints `From …` first).
pub(crate) fn run_git_checked_all(
    git: &Path,
    dir: &Path,
    args: &[&str],
    cap: Duration,
    env: &[(&str, &str)],
) -> Result<String, String> {
    let opts = RunOptions {
        capture_stderr: true,
        ..RunOptions::git(cap)
    };
    checked(git, dir, args, &opts, env)
}

/// `run_git_checked_all` for a command whose hook may leave something running (a watcher, a daemon), which then holds
/// git's output open: that isn't waited for.
pub(crate) fn run_git_hooked(
    git: &Path,
    dir: &Path,
    args: &[&str],
    cap: Duration,
) -> Result<String, String> {
    let opts = RunOptions {
        capture_stderr: true,
        output_grace: Some(HOOK_GRACE),
        so_far: true,
        ..RunOptions::git(cap)
    };
    checked(git, dir, args, &opts, &[])
}

fn checked(
    git: &Path,
    dir: &Path,
    args: &[&str],
    opts: &RunOptions,
    env: &[(&str, &str)],
) -> Result<String, String> {
    let mut command = Command::new(git);
    command
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        // English messages: callers match on git's words ("couldn't find remote ref").
        .env("LC_ALL", "C")
        .envs(env.iter().copied());
    match run(command, None, opts) {
        Ran::Exited(Some(0), (out, _)) => {
            String::from_utf8(out).map_err(|_| "git could not run".to_string())
        }
        Ran::Exited(_, (_, err)) => {
            let err = String::from_utf8_lossy(&err).into_owned();
            if err.trim().is_empty() {
                Err("git failed".to_string())
            } else {
                Err(err)
            }
        }
        Ran::TimedOut => Err("git timed out".to_string()),
        Ran::Failed => Err("git could not run".to_string()),
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
