//! The only code that adds a worktree: `.fuxx/worktrees/<name>` in the project's main folder, on a new branch of that
//! name, with what `.worktreeinclude` lists. All of it, or nothing: a failure takes back what this attempt made. The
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
use super::{Listed, Listing, base, included, list};
use crate::branches::valid_branch;
use crate::run::{SWITCH_CAP, run_git, run_git_checked, run_git_hooked};
use crate::status::ignored;
use crate::sync::refusal;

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

/// Why a name can't be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadName {
    Empty,
    /// git takes no branch of that name.
    Refused,
    /// A branch has it.
    Branch,
    /// This branch is in the way: git can't have both `feat` and `feat/x`.
    Beside(String),
    /// Something is in its folder already.
    Folder,
    /// It would go inside this worktree.
    Inside(String),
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

/// Makes the worktree `name` of the repository at `home`, on a new branch at `from` (`Start::full`).
pub fn make(git: &Path, home: &Path, name: &str, from: &str) -> Result<Made, NotMade> {
    make_checked(git, home, name, from, &|| ())
}

/// `make`, with `checked` called once every check has passed and nothing is made yet: the tests' way in between.
fn make_checked(
    git: &Path,
    home: &Path,
    name: &str,
    from: &str,
    checked: &dyn Fn(),
) -> Result<Made, NotMade> {
    let silent = || NotMade::Git("git gave no answer".into());
    let listing = list(git, home).ok_or_else(silent)?;
    let main = main_of(&listing).ok_or_else(silent)?.path.clone();
    let branches = branches(git, &main).ok_or_else(silent)?;
    if let Some(bad) = bad_name(git, &main, name, &branches, &listing.worktrees) {
        return Err(NotMade::Name(bad));
    }
    let start = format!("{from}^{{commit}}");
    let Some(commit) = run_git(git, &main, &["rev-parse", "-q", "--verify", &start]) else {
        return Err(match branches.is_empty() {
            true => NotMade::NoCommit,
            false => NotMade::Git(format!("{from} is there no more")),
        });
    };
    let commit = commit.trim();
    let files = included(git, &main).ok_or_else(silent)?;
    keep_out_of_status(git, &main, name).map_err(NotMade::Git)?;
    checked();

    let full = format!("refs/heads/{name}");
    // The zeros say it must not exist: git checks that in the same step.
    let none = "0".repeat(commit.len());
    let why = format!("branch: Created from {from}");
    let branch = ["update-ref", "-m", &why, &full, commit, &none];
    if let Err(words) = run_git_checked(git, &main, &branch, SWITCH_CAP, &[]) {
        let now = self::branches(git, &main).unwrap_or_default();
        let bad = bad_name(git, &main, name, &now, &listing.worktrees);
        return Err(bad.map_or(NotMade::Git(words), NotMade::Name));
    }

    let path = main.join(FOLDER).join(name);
    let or_left = |no: NotMade, why: String| {
        let path = match take_back(git, &main, &path, name, commit) {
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

fn main_of(listing: &Listing) -> Option<&Listed> {
    listing.worktrees.iter().find(|l| l.main)
}

/// The worktree listed at `path`.
pub(super) fn placed<'a>(listing: &'a Listing, path: &Path) -> Option<&'a Listed> {
    let path = real(path);
    listing.worktrees.iter().find(|l| real(&l.path) == path)
}

/// `path` as the disk has it, its last parts as they are where they don't exist yet.
fn real(path: &Path) -> PathBuf {
    match (fs::canonicalize(path), path.parent(), path.file_name()) {
        (Ok(real), ..) => real,
        (Err(_), Some(above), Some(name)) => real(above).join(name),
        _ => path.to_path_buf(),
    }
}

/// Nothing there, or an empty folder: git takes both.
pub(super) fn vacant(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(m) => m.is_dir() && fs::read_dir(path).is_ok_and(|mut d| d.next().is_none()),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}

fn branches(git: &Path, main: &Path) -> Option<Vec<String>> {
    let refs = run_git(
        git,
        main,
        &["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"],
    )?;
    Some(refs.lines().map(str::to_string).collect())
}

/// Why `name` can't be, beside these `branches` and worktrees; none: it can.
fn bad_name(
    git: &Path,
    main: &Path,
    name: &str,
    branches: &[String],
    listed: &[Listed],
) -> Option<BadName> {
    if name.is_empty() {
        return Some(BadName::Empty);
    }
    if !valid_branch(git, main, name) {
        return Some(BadName::Refused);
    }
    // A Mac's disk takes `Feat` and `feat` for one, for the branch's file as for the folder.
    let low = |s: &str| s.to_lowercase();
    let under = |a: &str, b: &str| low(a).starts_with(&format!("{}/", low(b)));
    if branches.iter().any(|b| low(b) == low(name)) {
        return Some(BadName::Branch);
    }
    if let Some(b) = branches.iter().find(|b| under(b, name) || under(name, b)) {
        return Some(BadName::Beside(b.clone()));
    }
    let folder = main.join(FOLDER);
    let path = real(&folder.join(name));
    let mut linked = listed.iter().filter(|l| !l.main);
    let around = linked.find(|l| {
        let at = real(&l.path);
        path != at && path.starts_with(at)
    });
    if let Some(l) = around {
        let shown = l.path.strip_prefix(&folder).unwrap_or(&l.path);
        return Some(BadName::Inside(shown.display().to_string()));
    }
    (!vacant(&path)).then_some(BadName::Folder)
}

/// Sees to it that `git status` says nothing of the worktree `name`: a line in the repository's own `info/exclude`,
/// where git doesn't ignore its folder already.
fn keep_out_of_status(git: &Path, main: &Path, name: &str) -> Result<(), String> {
    let folder = Path::new(FOLDER).join(name);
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
