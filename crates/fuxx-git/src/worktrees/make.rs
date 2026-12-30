//! The only code that adds a worktree: `.fuxx/worktrees/<name>` in the project's main folder, on a new branch of that
//! name or on one that is there (`On`), with what `.worktreeinclude` lists. All of it, or nothing: a failure takes back what this attempt made. The
//! branch is made first and create-only, so one that was there, or came meanwhile, is never taken for its own (git
//! itself leaves the branch behind when a `worktree add -b` fails).
//!
//! Must not: force git, delete anything itself (`remove::take_back` asks git), or write to `.gitignore`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::include::{NotCopied, copy_in};
use super::remove::{Rest, take_back};
use super::spot::{bad_place, main_of, placed};
use super::{Listed, base, included, list};
use crate::branch_name::{BadName, bad_branch};
use crate::branches::names;
use crate::run::{SWITCH_CAP, run_git, run_git_checked, run_git_hooked};
use crate::status::ignored;
use crate::sync::refusal;
use crate::track::{Tracking, track};

/// Where fuxx's worktrees go, in the main folder.
pub const FOLDER: &str = ".fuxx/worktrees";

/// How long git may take to fill the folder (a big project, its hooks): only for a git that has truly hung.
const ADD_CAP: Duration = Duration::from_secs(15 * 60);

/// A branch one can start from: how it reads (`master`, `origin/x`) and its whole ref.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub name: String,
    pub full: String,
}

/// What a new worktree can be made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// The folder it goes in, under `FOLDER`.
    pub main: PathBuf,
    /// The default branch, then the local ones, then origin's that no local one has; the newest first. Empty: no
    /// commit yet.
    pub starts: Vec<Start>,
    /// The files it gets a copy of (`included`).
    pub copies: Vec<PathBuf>,
}

/// Why there is no new worktree. Nothing is left of the attempt, but for `Left`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotMade {
    Name(BadName),
    /// The project has no commit to start from.
    NoCommit,
    /// git's own words.
    Git(String),
    Copy {
        file: PathBuf,
        why: String,
    },
    /// It failed, for `why`, and not all of it could be taken back: its folder is left, or (none) its branch alone.
    Left {
        path: Option<PathBuf>,
        why: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub at: Listed,
    /// Listed files that weren't copied (`copy_in`).
    pub left_out: Vec<PathBuf>,
    /// What git complained about, the worktree being whole all the same: its `post-checkout` hook failed.
    pub said: Option<String>,
}

/// What the repository at `home` offers a new worktree; none: it has no main folder (bare), or git failed.
pub fn offer(git: &Path, home: &Path) -> Option<Offer> {
    let listing = list(git, home)?;
    let at = main_of(&listing)?;
    let main = at.path.clone();
    let first = base(git, &main).map(|b| b.name).or(at.branch.clone());
    let refs = run_git(
        git,
        &main,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname)",
            "refs/heads",
            "refs/remotes/origin",
        ],
    )?;
    Some(Offer {
        starts: starts(&refs, first.as_deref()),
        copies: included(git, &main)?,
        main,
    })
}

/// `refs` (whole ones, a line each) as `Offer::starts` has them; `first`: the default branch.
fn starts(refs: &str, first: Option<&str>) -> Vec<Start> {
    let start = |name: &str, full: &str| Start {
        name: name.to_string(),
        full: full.to_string(),
    };
    let short = |prefix| move |full: &'_ str| full.strip_prefix(prefix).map(str::to_string);
    let local: Vec<String> = refs.lines().filter_map(short("refs/heads/")).collect();
    let origin = refs
        .lines()
        .filter_map(short("refs/remotes/origin/"))
        .filter(|name| name != "HEAD" && !local.contains(name));
    let mut all: Vec<Start> = local
        .iter()
        .map(|name| start(name, &format!("refs/heads/{name}")))
        .collect();
    all.extend(origin.map(|name| {
        let full = format!("refs/remotes/origin/{name}");
        start(&format!("origin/{name}"), &full)
    }));
    let is_first =
        |s: &Start| first.is_some_and(|f| s.name.strip_prefix("origin/").unwrap_or(&s.name) == f);
    // Stable: the rest keeps its order.
    all.sort_by_key(|s| !is_first(s));
    all
}

/// The branch a new worktree is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On<'a> {
    /// One it makes, at `from` (`Start::full`, or HEAD).
    New { name: &'a str, from: &'a str },
    /// One that is there.
    Local(&'a str),
    /// One origin has: a local branch that tracks it is made first.
    Origin(&'a str),
}

impl<'a> On<'a> {
    fn name(&self) -> &'a str {
        match *self {
            On::New { name, .. } | On::Local(name) | On::Origin(name) => name,
        }
    }

    /// Where it is or starts.
    fn start(&self) -> String {
        match self {
            On::New { from, .. } => from.to_string(),
            On::Local(name) => format!("refs/heads/{name}"),
            On::Origin(name) => format!("refs/remotes/origin/{name}"),
        }
    }
}

/// Makes the worktree `name` of the repository at `home`, on a new branch at `from` (`Start::full`), in the folder of its
/// name.
pub fn make(git: &Path, home: &Path, name: &str, from: &str) -> Result<Made, NotMade> {
    make_checked(git, home, &On::New { name, from }, None, &|| ())
}

/// Makes a worktree of the repository at `home` in the folder `at` (`spot`), on `on`.
pub fn make_on(git: &Path, home: &Path, on: &On, at: &Path) -> Result<Made, NotMade> {
    make_checked(git, home, on, Some(at), &|| ())
}

/// What an attempt made of the branch: only that is taken back.
enum Own {
    /// It was there before.
    Nothing,
    New,
    Twin(Tracking),
}

/// `make_on`, `at` none: the folder of its name. `checked` is called once every check has passed and nothing is made yet:
/// the tests' way in between.
fn make_checked(
    git: &Path,
    home: &Path,
    on: &On,
    at: Option<&Path>,
    checked: &dyn Fn(),
) -> Result<Made, NotMade> {
    let silent = || NotMade::Git("git gave no answer".into());
    let listing = list(git, home).ok_or_else(silent)?;
    let main = main_of(&listing).ok_or_else(silent)?.path.clone();
    let name = on.name();
    let path = at.map_or_else(|| main.join(FOLDER).join(name), Path::to_path_buf);
    let bad = |branches: &[String]| {
        let bad = match on {
            On::Local(_) => name.starts_with('-').then_some(BadName::Refused),
            _ => bad_branch(git, &main, name, branches),
        };
        bad.or_else(|| bad_place(&main, &path, &listing.worktrees))
    };
    let branches = names(git, &main).ok_or_else(silent)?;
    if let Some(bad) = bad(&branches) {
        return Err(NotMade::Name(bad));
    }
    let from = on.start();
    let start = format!("{from}^{{commit}}");
    let Some(commit) = run_git(git, &main, &["rev-parse", "-q", "--verify", &start]) else {
        return Err(match (branches.is_empty(), on) {
            (true, On::New { .. }) => NotMade::NoCommit,
            (false, On::New { .. }) => NotMade::Git(format!("{from} is there no more")),
            _ => NotMade::Git(format!("{name} is there no more")),
        });
    };
    let commit = commit.trim();
    let files = included(git, &main).ok_or_else(silent)?;
    keep_out_of_status(git, &main, &path).map_err(NotMade::Git)?;
    checked();

    let own = match on {
        On::Local(_) => Ok(Own::Nothing),
        On::Origin(_) => track(git, &main, name).map(Own::Twin),
        On::New { .. } => new_branch(git, &main, name, &from, commit).map(|()| Own::New),
    };
    let own = own.map_err(|words| {
        let now = names(git, &main).unwrap_or_default();
        bad(&now).map_or(NotMade::Git(words), NotMade::Name)
    })?;
    let or_left = |no: NotMade, why: String| {
        let made = matches!(own, Own::New).then_some(commit);
        let rest = match (take_back(git, &main, &path, name, made), &own) {
            (Rest::Nothing, Own::Twin(twin)) if !twin.undo(git, &main) => Rest::Branch,
            (rest, _) => rest,
        };
        let path = match rest {
            Rest::Nothing => return no,
            Rest::Branch => None,
            Rest::Folder => Some(path.clone()),
        };
        NotMade::Left { path, why }
    };
    let at = path.to_string_lossy();
    // Quiet, or git's progress comes before what a hook says.
    let add = ["worktree", "add", "-q", &at, name];
    let said = run_git_hooked(git, &main, &add, ADD_CAP)
        .err()
        .map(|e| refusal(&e));
    let there = list(git, &main).and_then(|l| placed(&l, &path).cloned());
    let whole = there
        .as_ref()
        .is_some_and(|l| l.lock.is_none() && l.branch.as_deref() == Some(name));
    if let Some(words) = said.as_ref().filter(|_| !whole) {
        return Err(or_left(NotMade::Git(words.clone()), words.clone()));
    }
    match copy_in(&main, &path, &files, &|files| ignored(git, &path, files)) {
        Ok(left_out) => Ok(Made {
            at: there.unwrap_or_else(|| Listed {
                path: path.clone(),
                head: commit.to_string(),
                branch: Some(name.to_string()),
                main: false,
                lock: None,
            }),
            left_out,
            said,
        }),
        Err(NotCopied { file, why }) => {
            let words = format!("{} couldn't be copied: {why}", file.display());
            Err(or_left(NotMade::Copy { file, why }, words))
        }
    }
}

/// Makes branch `name` at `commit`, only if there is none.
fn new_branch(git: &Path, main: &Path, name: &str, from: &str, commit: &str) -> Result<(), String> {
    let full = format!("refs/heads/{name}");
    // The zeros say it must not exist: git checks that in the same step.
    let none = "0".repeat(commit.len());
    let why = format!("branch: Created from {from}");
    let branch = ["update-ref", "-m", &why, &full, commit, &none];
    run_git_checked(git, main, &branch, SWITCH_CAP, &[]).map(|_| ())
}

/// Sees to it that `git status` says nothing of the worktree at `path`: a line in the repository's own `info/exclude`,
/// where git doesn't ignore its folder already.
fn keep_out_of_status(git: &Path, main: &Path, path: &Path) -> Result<(), String> {
    let folder = path.strip_prefix(main).unwrap_or(path).to_path_buf();
    let silent = || "git gave no answer".to_string();
    if !ignored(git, main, &[folder]).ok_or_else(silent)?.is_empty() {
        return Ok(());
    }
    let at = run_git(git, main, &["rev-parse", "--git-path", "info/exclude"]).ok_or_else(silent)?;
    let at = main.join(at.trim_end_matches('\n'));
    add_line(&at, &format!("{FOLDER}/"))
        .map_err(|e| format!("{} couldn't be written: {}", at.display(), e.kind()))
}

/// Adds `line` to the end of `file`, made if it isn't there.
fn add_line(file: &Path, line: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let before = match fs::read(file) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let open = before.last().is_some_and(|&b| b != b'\n');
    let end = if open { "\n" } else { "" };
    let mut file = OpenOptions::new().create(true).append(true).open(file)?;
    file.write_all(format!("{end}{line}\n").as_bytes())
}

#[cfg(test)]
#[path = "make_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "on_tests.rs"]
mod on_tests;
