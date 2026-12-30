//! The branch switcher's git (note 66 §2, §5, §6): one read of the repo's branches and dirt,
//! the files a switch would touch, the auto/button fetch, and the switch itself. The first
//! fuxx feature that changes a user's repo, so every command is spelled out and a name typed
//! by the user is never put where git could read it as an option.

use crate::branch_list::{FileState, Head, LocalRef, RemoteRef, Target, parse_refs};
use crate::run::{FETCH_CAP, SWITCH_CAP, run_git, run_git_bytes, run_git_checked};
use crate::status::{Mark, parse_sides};
use crate::worktrees::Base;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Everything the modal shows, read in one go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// The repo's top folder; every path below is relative to it.
    pub root: PathBuf,
    pub head: Head,
    pub local: Vec<LocalRef>,
    pub origin: Vec<RemoteRef>,
    /// Local branches with no upstream but a same-named origin ref: (ahead, behind) of it.
    pub pushed: HashMap<String, (u32, u32)>,
    pub has_origin: bool,
    /// Changed or untracked paths, root-relative, and what each is.
    pub dirty: HashMap<PathBuf, FileState>,
    /// Commits only HEAD reaches; counted only when detached.
    pub orphans: usize,
}

const REFS_FORMAT: &str = "--format=%(refname)%00%(upstream)%00%(upstream:track)%00%(committerdate:unix)\
    %00%(contents:subject)%00%(authorname)%00%(worktreepath)%00%(objectname)";

/// The repository's local branches and origin's.
pub(crate) fn refs(git: &Path, root: &Path) -> Option<(Vec<LocalRef>, Vec<RemoteRef>)> {
    let args = [
        "for-each-ref",
        REFS_FORMAT,
        "refs/heads",
        "refs/remotes/origin",
    ];
    // Lossy: a commit's first line may be in any encoding.
    let out = run_git_bytes(git, root, &args).success()?;
    Some(parse_refs(&String::from_utf8_lossy(&out)))
}

/// The local branches' names.
pub(crate) fn names(git: &Path, root: &Path) -> Option<Vec<String>> {
    let format = "--format=%(refname:lstrip=2)";
    let out = run_git(git, root, &["for-each-ref", format, "refs/heads"])?;
    Some(out.lines().map(str::to_string).collect())
}

/// The local branches one of `base`'s refs has all of.
pub fn merged(git: &Path, root: &Path, base: &Base) -> Option<HashSet<String>> {
    let mut found = HashSet::new();
    for full in &base.refs {
        let within = format!("--merged={full}");
        let format = "--format=%(refname:lstrip=2)";
        let out = run_git(git, root, &["for-each-ref", &within, format, "refs/heads"])?;
        found.extend(out.lines().map(str::to_string));
    }
    Some(found)
}

/// What each file `git status --porcelain=v1 -z` lists is: one that is gone, then a new one, then one with changes not
/// staged says so before the rest.
fn states(z: &[u8]) -> HashMap<PathBuf, FileState> {
    let rank = |s: &FileState| match s {
        FileState::Deleted => 3,
        FileState::New => 2,
        FileState::Modified => 1,
        FileState::Staged => 0,
    };
    let mut found: HashMap<PathBuf, FileState> = HashMap::new();
    for (path, mark, staged, _) in parse_sides(z) {
        let state = match (mark, staged) {
            (Mark::Deleted, _) => FileState::Deleted,
            (Mark::Added, _) => FileState::New,
            (Mark::Modified, false) => FileState::Modified,
            (Mark::Modified, true) => FileState::Staged,
        };
        let had = found.entry(path).or_insert(state);
        if rank(&state) > rank(had) {
            *had = state;
        }
    }
    found
}

/// `None` outside a repo (or when git fails).
pub fn read(git: &Path, dir: &Path) -> Option<Snapshot> {
    let root =
        PathBuf::from(run_git(git, dir, &["rev-parse", "--show-toplevel"])?.trim_end_matches('\n'));
    let head = match run_git(git, &root, &["symbolic-ref", "-q", "--short", "HEAD"]) {
        Some(name) => {
            let name = name.trim().to_string();
            if run_git(git, &root, &["rev-parse", "-q", "--verify", "HEAD"]).is_some() {
                Head::Branch(name)
            } else {
                Head::Unborn(name)
            }
        }
        None => Head::Detached(
            run_git(git, &root, &["rev-parse", "--short", "HEAD"])?
                .trim()
                .to_string(),
        ),
    };
    let (local, origin) = refs(git, &root)?;
    let mut pushed = HashMap::new();
    for branch in local.iter().filter(|b| b.upstream.is_none()) {
        if origin.iter().any(|o| o.name == branch.name) {
            let range = format!("refs/heads/{0}...refs/remotes/origin/{0}", branch.name);
            if let Some(counts) =
                run_git(git, &root, &["rev-list", "--left-right", "--count", &range])
            {
                let mut n = counts.split_whitespace().map(|n| n.parse::<u32>());
                if let (Some(Ok(ahead)), Some(Ok(behind))) = (n.next(), n.next()) {
                    pushed.insert(branch.name.clone(), (ahead, behind));
                }
            }
        }
    }
    let has_origin = run_git(git, &root, &["remote"])?
        .lines()
        .any(|r| r == "origin");
    // At the root, so every path is root-relative whatever folder `dir` is in; `-uall` so a
    // file in a new folder is listed itself, not as `folder/`; `--no-renames` so a staged rename
    // lists its old path too (git refuses a switch that would touch it).
    let dirty = run_git_bytes(
        git,
        &root,
        &["status", "--porcelain=v1", "-z", "-uall", "--no-renames"],
    )
    .success()
    .map(|z| states(&z))?;
    let orphans = if matches!(head, Head::Detached(_)) {
        run_git(
            git,
            &root,
            &[
                "rev-list",
                "--count",
                "HEAD",
                "--not",
                "--branches",
                "--remotes",
            ],
        )
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(0)
    } else {
        0
    };
    Some(Snapshot {
        root,
        head,
        local,
        origin,
        pushed,
        has_origin,
        dirty,
        orphans,
    })
}

/// The files that differ between HEAD and `target` (root-relative): where a switch could
/// collide with the working tree's changes. `None` if git fails.
pub fn changed(git: &Path, root: &Path, target: &Target) -> Option<HashSet<PathBuf>> {
    changed_at(git, root, &target.full())
}

/// `changed`, for any whole ref.
pub fn changed_at(git: &Path, root: &Path, full: &str) -> Option<HashSet<PathBuf>> {
    let out = run_git_bytes(
        git,
        root,
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "HEAD",
            full,
            "--",
        ],
    )
    .success()?;
    Some(
        out.split(|&b| b == 0)
            .filter(|p| !p.is_empty())
            .map(|p| {
                use std::os::unix::ffi::OsStrExt;
                PathBuf::from(std::ffi::OsStr::from_bytes(p))
            })
            .collect(),
    )
}

/// Who may ask the user for credentials: `Auto` (on opening the modal) must never open a
/// window; `Button` (the user asked) may let a credential helper open its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchMode {
    Auto,
    Button,
}

impl FetchMode {
    pub(crate) fn env(self) -> &'static [(&'static str, &'static str)] {
        match self {
            FetchMode::Auto => &[
                ("GCM_INTERACTIVE", "never"),
                ("GIT_ASKPASS", "/usr/bin/false"),
                ("SSH_ASKPASS_REQUIRE", "never"),
            ],
            FetchMode::Button => &[],
        }
    }
}

/// `fetch --prune origin`.
pub fn fetch(git: &Path, root: &Path, mode: FetchMode) -> Result<(), String> {
    run_git_checked(
        git,
        root,
        &["fetch", "--prune", "origin"],
        FETCH_CAP,
        mode.env(),
    )
    .map(|_| ())
}

/// A name that may go to git as a branch: not empty, not an option (`-f`), not `@` (git's
/// HEAD, which `check-ref-format --branch` lets through), and one git itself accepts
/// (`check-ref-format --branch`, which also expands `@{-1}`: so it must print back exactly the
/// name).
pub(crate) fn valid_branch(git: &Path, root: &Path, name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name != "@"
        && run_git(git, root, &["check-ref-format", "--branch", name])
            .is_some_and(|out| out.trim_end_matches('\n') == name)
}

/// Fetch one branch from origin (a typed name that isn't in the list): `Ok(true)` if fetched,
/// `Ok(false)` if the name is invalid or origin doesn't have it.
pub fn fetch_branch(git: &Path, root: &Path, name: &str, mode: FetchMode) -> Result<bool, String> {
    if !valid_branch(git, root, name) {
        return Ok(false);
    }
    let spec = format!("refs/heads/{name}:refs/remotes/origin/{name}");
    match run_git_checked(
        git,
        root,
        &["fetch", "origin", &spec],
        FETCH_CAP,
        mode.env(),
    ) {
        Ok(_) => Ok(true),
        Err(e) if e.contains("couldn't find remote ref") => Ok(false),
        Err(e) => Err(e),
    }
}

/// Switch to `target`. The only command that changes the work tree is
/// `switch --no-guess <name>` to a local branch that exists (no `-c`, no `-C`, no force, no
/// guessing a branch from origin's): git refuses it whole, before touching the tree, or does
/// it. A name that could be read as an option is refused here (branch names from refs can't
/// start with `-`).
///
/// An origin branch is first made into a local one, as `--track` would make it, by commands
/// that never touch the tree: `branch --no-track <name> refs/remotes/origin/<name>` (which
/// refuses cleanly if a local branch has the name, or clashes with it as a folder:
/// `feature` against `feature/x`), then its upstream (`branch.<name>.remote` = origin,
/// `branch.<name>.merge` = `refs/heads/<name>`), which works whatever origin's fetch refspecs
/// are. Then the switch. If the upstream can't be written, or git refuses the switch, what was
/// just made is taken back (`unmake`): the repo is as it was, and git's first refusal is the
/// answer.
pub fn switch(git: &Path, root: &Path, target: &Target) -> Result<(), String> {
    let name = target.name();
    if name.starts_with('-') {
        return Err("not a branch name".to_string());
    }
    let switch_to =
        || run_git_checked(git, root, &["switch", "--no-guess", name], SWITCH_CAP, &[]).map(|_| ());
    if matches!(target, Target::Local(_)) {
        return switch_to();
    }
    let local = format!("refs/heads/{name}");
    let remote = format!("refs/remotes/origin/{name}");
    run_git_checked(
        git,
        root,
        &["branch", "--no-track", name, &remote],
        SWITCH_CAP,
        &[],
    )?;
    // The commit it was made at: only a branch still there is taken back.
    let Some(made_at) = run_git(git, root, &["rev-parse", "--verify", "-q", &local])
        .map(|oid| oid.trim().to_string())
    else {
        return Err("git could not read the branch it made".to_string());
    };
    let mut written = Vec::new();
    for (key, value) in [("remote", "origin"), ("merge", local.as_str())] {
        let key = format!("branch.{name}.{key}");
        let before = run_git(git, root, &["config", "--get", &key]).map(|v| v.trim().to_string());
        match run_git_checked(git, root, &["config", &key, value], SWITCH_CAP, &[]) {
            Ok(_) => written.push((key, before)),
            Err(e) => {
                unmake(git, root, name, &made_at, &written);
                return Err(e);
            }
        }
    }
    switch_to().inspect_err(|_| unmake(git, root, name, &made_at, &written))
}

/// Take back the branch `switch` just made (and the upstream keys it wrote, to their values
/// before): the branch is deleted only while it still points at `made_at` (git checks, in the
/// same step) and HEAD isn't on it; nothing else is ever deleted.
fn unmake(
    git: &Path,
    root: &Path,
    name: &str,
    made_at: &str,
    written: &[(String, Option<String>)],
) {
    let local = format!("refs/heads/{name}");
    let on_it = run_git(git, root, &["symbolic-ref", "-q", "HEAD"])
        .is_some_and(|head| head.trim() == local);
    if on_it {
        return;
    }
    for (key, before) in written.iter().rev() {
        let args: Vec<&str> = match before {
            Some(value) => vec!["config", key, value],
            None => vec!["config", "--unset", key],
        };
        let _ = run_git_checked(git, root, &args, SWITCH_CAP, &[]);
    }
    let _ = run_git_checked(
        git,
        root,
        &["update-ref", "-d", &local, made_at],
        SWITCH_CAP,
        &[],
    );
}

#[cfg(test)]
#[path = "branches_tests.rs"]
mod tests;
