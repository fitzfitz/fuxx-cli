//! The Changes tab's branch bar (M11v, note 73): where the followed terminal's branch stands
//! against origin, read from local git only (no network), the one action worth a button
//! (Pull, Push or Publish) and the words the bar says.
//!
//! `read` and `run` are blocking (background work); everything else is pure and tested.
//!
//! The actions never lose work: Pull is fast-forward only, Push and Publish never force, and
//! no command takes a typed name (Publish pushes `HEAD`). Git's refusal is the answer.

use crate::branch_list::{Head, Track, parse_track};
use crate::branches::{FetchMode, fetch};
use crate::run::{FETCH_CAP, SWITCH_CAP, run_git, run_git_checked_all};
use std::path::Path;
use std::time::SystemTime;

/// The branch's upstream, as git tracks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Upstream {
    /// No upstream set.
    None,
    /// Set to a branch that isn't origin's (`upstream/main`, a local branch): the bar offers
    /// nothing for it (only origin is in M11v).
    Other(String),
    /// Set, but origin's branch is gone.
    Gone,
    Track {
        ahead: u32,
        behind: u32,
    },
}

/// Where the branch stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sync {
    pub head: Head,
    pub upstream: Upstream,
    pub has_origin: bool,
    /// When origin was last fetched here (`FETCH_HEAD`'s time); none: never.
    pub fetched: Option<SystemTime>,
    /// A branch not on origin yet (no upstream): where it stands against origin's default
    /// branch, the one it most likely came from (M11x); none when there's no such branch.
    pub base: Option<Base>,
}

/// A local-only branch against origin's default branch (`origin/main`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    pub name: String,
    pub ahead: u32,
    pub behind: u32,
}

/// `git rev-list --left-right --count HEAD...<base>`'s answer: (ahead, behind).
pub fn parse_counts(out: &str) -> Option<(u32, u32)> {
    let mut parts = out.split_whitespace();
    let ahead = parts.next()?.parse().ok()?;
    let behind = parts.next()?.parse().ok()?;
    Some((ahead, behind))
}

/// What a bar button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Fetch,
    Pull(u32),
    Push(u32),
    Publish,
}

/// The line's colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Faint,
    Good,
    Warn,
    Bad,
}

/// After this long since the last fetch, showing a repo fetches it once (`FetchMode::Auto`).
pub const AUTO_FETCH_AFTER: u64 = 300;

/// The upstream from `for-each-ref`'s `%(upstream)` and `%(upstream:track)` fields.
pub fn upstream_of(upstream: &str, track: &str) -> Upstream {
    let upstream = upstream.trim();
    if upstream.is_empty() {
        return Upstream::None;
    }
    if !upstream.starts_with("refs/remotes/origin/") {
        let short = upstream
            .strip_prefix("refs/remotes/")
            .or_else(|| upstream.strip_prefix("refs/heads/"))
            .unwrap_or(upstream);
        return Upstream::Other(short.to_string());
    }
    match parse_track(track) {
        Track::Gone => Upstream::Gone,
        Track::Diverged { ahead, behind } => Upstream::Track { ahead, behind },
        Track::Even | Track::None => Upstream::Track {
            ahead: 0,
            behind: 0,
        },
    }
}

/// The one accent button: Pull when only behind, Push when only ahead, Publish for a branch
/// with no upstream (origin there); none otherwise (up to date, diverged, gone, detached).
pub fn action(sync: &Sync) -> Option<Action> {
    if !matches!(sync.head, Head::Branch(_)) {
        return None;
    }
    match sync.upstream {
        Upstream::Track { ahead: 0, behind } if behind > 0 => Some(Action::Pull(behind)),
        Upstream::Track { ahead, behind: 0 } if ahead > 0 => Some(Action::Push(ahead)),
        Upstream::None if sync.has_origin => Some(Action::Publish),
        _ => None,
    }
}

/// Whether Fetch shows: only with an `origin` remote.
pub fn shows_fetch(sync: &Sync) -> bool {
    sync.has_origin
}

/// The line under the branch, and its colour.
pub fn line(sync: &Sync, now: SystemTime) -> (String, Tone) {
    let fetched = |words: String| match sync.fetched {
        Some(at) => format!("{words} \u{b7} fetched {}", ago_label(at, now)),
        None => words,
    };
    if matches!(sync.head, Head::Detached(_)) {
        return ("Detached HEAD".into(), Tone::Faint);
    }
    if !sync.has_origin {
        return ("No remote named origin".into(), Tone::Faint);
    }
    match &sync.upstream {
        Upstream::Other(name) => (format!("Tracks {name} \u{b7} not origin"), Tone::Faint),
        Upstream::None => match &sync.base {
            None => ("Local only \u{b7} not on origin".into(), Tone::Faint),
            Some(Base {
                name,
                ahead,
                behind,
            }) => {
                let against = match (ahead, behind) {
                    (0, 0) => format!("even with {name}"),
                    (a, 0) => format!("\u{2191}{a} ahead of {name}"),
                    (0, b) => format!("\u{2193}{b} behind {name}"),
                    (a, b) => format!("\u{2191}{a} \u{2193}{b} vs {name}"),
                };
                (format!("Local only \u{b7} {against}"), Tone::Faint)
            }
        },
        Upstream::Gone => (fetched("Upstream gone".into()), Tone::Faint),
        Upstream::Track {
            ahead: 0,
            behind: 0,
        } => (fetched("\u{2713} Up to date".into()), Tone::Good),
        // "to pull" / "to push": the button's word, so the line says what to press (the
        // designers' review, 2026-11-22: "ahead" assumed git).
        Upstream::Track { ahead: 0, behind } => {
            (fetched(format!("\u{2193}{behind} to pull")), Tone::Faint)
        }
        Upstream::Track { ahead, behind: 0 } => {
            (fetched(format!("\u{2191}{ahead} to push")), Tone::Faint)
        }
        Upstream::Track { ahead, behind } => (
            format!(
                "\u{26a0} \u{2193}{behind} \u{2191}{ahead} diverged \u{b7} merge or rebase in the terminal"
            ),
            Tone::Warn,
        ),
    }
}

/// `just now`, `N min ago`, `N h ago`, `N d ago`.
pub fn ago_label(fetched: SystemTime, now: SystemTime) -> String {
    let secs = now.duration_since(fetched).map_or(0, |d| d.as_secs());
    match secs {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86_400 => format!("{} h ago", secs / 3600),
        _ => format!("{} d ago", secs / 86_400),
    }
}

/// `1 commit`, `2 commits`.
fn commits(n: u32) -> String {
    if n == 1 {
        "1 commit".into()
    } else {
        format!("{n} commits")
    }
}

/// A button's tooltip: what a click does — the git words, then what they mean in plain words
/// (your call, 2026-11-22: non-developers "need to learn as well").
pub fn tip(action: Action, branch: &str) -> String {
    let them = |n: u32| if n == 1 { "it" } else { "them" };
    match action {
        Action::Fetch => "Fetch from origin (check for new commits)".into(),
        Action::Pull(n) => format!(
            "Pull {} from origin (bring {} down here)",
            commits(n),
            them(n)
        ),
        Action::Push(n) => format!(
            "Push {} to origin (send {} up so others can see {})",
            commits(n),
            them(n),
            them(n)
        ),
        Action::Publish => format!("Publish {branch} to origin (put the branch up for others)"),
    }
}

/// The line while `action` runs.
pub fn working_text(action: Action) -> String {
    match action {
        Action::Fetch => "Fetching\u{2026}".into(),
        Action::Pull(n) => format!("Pulling {}\u{2026}", commits(n)),
        Action::Push(n) => format!("Pushing {}\u{2026}", commits(n)),
        Action::Publish => "Publishing\u{2026}".into(),
    }
}

/// The line after `action` failed with git's first line `err`.
pub fn failed_text(action: Action, err: &str) -> String {
    let verb = match action {
        Action::Fetch => "Fetch",
        Action::Pull(_) => "Pull",
        Action::Push(_) => "Push",
        Action::Publish => "Publish",
    };
    let err = err
        .strip_prefix("error: ")
        .or_else(|| err.strip_prefix("fatal: "))
        .unwrap_or(err);
    format!("{verb} failed: {err}")
}

/// Whether showing a repo fetched at `fetched` should fetch it: never fetched, or longer ago
/// than `AUTO_FETCH_AFTER`.
pub fn auto_fetch_due(fetched: Option<SystemTime>, now: SystemTime) -> bool {
    fetched.is_none_or(|at| {
        now.duration_since(at)
            .is_ok_and(|d| d.as_secs() > AUTO_FETCH_AFTER)
    })
}

/// Where the branch at `root` stands. Blocking; local git only. None when git fails.
pub fn read(git: &Path, root: &Path) -> Option<Sync> {
    // The full ref, not `--short`: with a tag named like the branch, `--short` says
    // `heads/<name>`.
    let head = match run_git(git, root, &["symbolic-ref", "-q", "HEAD"]) {
        Some(full) => {
            let full = full.trim();
            let name = full.strip_prefix("refs/heads/").unwrap_or(full).to_string();
            if run_git(git, root, &["rev-parse", "-q", "--verify", "HEAD"]).is_some() {
                Head::Branch(name)
            } else {
                Head::Unborn(name)
            }
        }
        None => Head::Detached(
            run_git(git, root, &["rev-parse", "--short", "HEAD"])?
                .trim()
                .to_string(),
        ),
    };
    let upstream = match &head {
        Head::Branch(name) => {
            let refname = format!("refs/heads/{name}");
            let out = run_git(
                git,
                root,
                &[
                    "for-each-ref",
                    "--format=%(upstream)%00%(upstream:track)",
                    &refname,
                ],
            )?;
            let mut fields = out.trim_end_matches('\n').split('\0');
            upstream_of(fields.next().unwrap_or(""), fields.next().unwrap_or(""))
        }
        _ => Upstream::None,
    };
    let has_origin = run_git(git, root, &["remote"])?
        .lines()
        .any(|r| r == "origin");
    let fetched = run_git(git, root, &["rev-parse", "--git-path", "FETCH_HEAD"])
        .map(|p| root.join(p.trim_end_matches('\n')))
        .and_then(|p| std::fs::metadata(p).ok())
        .and_then(|m| m.modified().ok());
    // Not on origin yet: against origin's default branch (`origin/HEAD`, else main or master).
    let base = match (&head, &upstream, has_origin) {
        (Head::Branch(_), Upstream::None, true) => base_of(git, root),
        _ => None,
    };
    Some(Sync {
        head,
        upstream,
        has_origin,
        fetched,
        base,
    })
}

/// Origin's default branch as `origin/<name>`: `origin/HEAD` as git knows it, else `origin/main`, else
/// `origin/master`; none when origin has none of them (or git fails).
pub(crate) fn origin_default(git: &Path, root: &Path) -> Option<String> {
    run_git(git, root, &["rev-parse", "--abbrev-ref", "origin/HEAD"])
        .map(|s| s.trim().to_string())
        .filter(|s| s.starts_with("origin/") && s != "origin/HEAD")
        .or_else(|| {
            ["origin/main", "origin/master"].into_iter().find_map(|b| {
                let full = format!("refs/remotes/{b}");
                run_git(git, root, &["rev-parse", "-q", "--verify", &full]).map(|_| b.to_string())
            })
        })
}

/// HEAD against origin's default branch (`origin_default`).
fn base_of(git: &Path, root: &Path) -> Option<Base> {
    let name = origin_default(git, root)?;
    let range = format!("HEAD...{name}");
    let out = run_git(git, root, &["rev-list", "--left-right", "--count", &range])?;
    let (ahead, behind) = parse_counts(&out)?;
    Some(Base {
        name,
        ahead,
        behind,
    })
}

/// Run `action` at `root`: `Ok` when git did it, else git's first line. `mode` says who may
/// ask for credentials (`Auto`: nobody).
pub fn run(git: &Path, root: &Path, action: Action, mode: FetchMode) -> Result<(), String> {
    let (args, cap): (&[&str], _) = match action {
        Action::Fetch => return fetch(git, root, mode),
        // A switch-sized cap: a pull killed half way could leave a half-updated tree.
        Action::Pull(_) => (&["pull", "--ff-only", "--no-rebase"], SWITCH_CAP),
        Action::Push(_) => (&["push"], FETCH_CAP),
        Action::Publish => (&["push", "-u", "origin", "HEAD"], FETCH_CAP),
    };
    run_git_checked_all(git, root, args, cap, mode.env())
        .map(|_| ())
        .map_err(|stderr| refusal(&stderr))
}

/// The line of git's stderr that says why it refused: a ` ! [rejected]` ref line, else the
/// first `error:` or `fatal:` line, else the first line (a pull prints `From …` first, a push
/// `To …`).
pub fn refusal(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines
        .iter()
        .find(|l| l.starts_with("! ["))
        .or_else(|| {
            lines
                .iter()
                .find(|l| l.starts_with("error:") || l.starts_with("fatal:"))
        })
        .or(lines.first())
        .map_or_else(|| "git failed".to_string(), |l| l.to_string())
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
