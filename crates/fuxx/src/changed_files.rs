//! The turn ledger popover's files (the 2026-11-25 chores, mockup A: "make it 20x better"): what
//! git and the disk say of the files a turn touched (`read_facts`, run off the UI thread), and
//! the rows the popover draws, grouped by folder (pure). A path only named in a script's text
//! (`icons/shapes/x.svg` written by a script run in `assets/`) is no file here, so it is dropped:
//! each file shows once, and folders never do.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::agent_ledger::{Changed, Ledger};

/// How a file stands against the last commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    /// There, and git says nothing of it (or no git to ask): a file only read.
    Unchanged,
}

/// What git and the disk say of a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileFacts {
    pub status: FileStatus,
    pub plus: Option<u32>,
    pub minus: Option<u32>,
    pub is_file: bool,
}

/// How the turn touched a file: changed it (its calls), a script did, or it only read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Changed,
    Script,
    Read,
}

/// A file's row: its name, how the turn touched it, its status and its +/− (none: not known).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRow {
    pub path: PathBuf,
    pub name: String,
    pub how: How,
    pub status: FileStatus,
    pub plus: Option<u32>,
    pub minus: Option<u32>,
}

impl FileRow {
    /// Whether the turn changed it: its own calls did, or a script did and git says it changed
    /// (your report: a script's edits went uncounted). The Done card's rows and every total.
    pub fn counts_as_changed(&self) -> bool {
        self.how == How::Changed
            || (self.how == How::Script && self.status != FileStatus::Unchanged)
    }
}

/// The popover's files (chore 36): every file the turn touched, under its folder; those in the
/// tab's folder (the project) apart from those outside it (an agent's logs in /tmp).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilesList {
    pub inside: Vec<Group>,
    pub outside: Vec<Group>,
}

/// The rows under one folder (relative to the tab's folder; `""`: its top).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub folder: String,
    pub rows: Vec<FileRow>,
}

/// What git and the disk say of `paths` (absolute, under `root`, the tab's folder). Blocking:
/// run off the UI thread. A path with nothing there and nothing in git gets no facts; outside a
/// repo (or without git) a file there is `Modified` with no counts. A new file's `+` is its lines.
pub fn read_facts(root: &Path, paths: &[PathBuf]) -> HashMap<PathBuf, FileFacts> {
    let in_git = fuxx_git::run::find_git().and_then(|git| git_facts(&git, root, paths));
    let (status, counts) = in_git.unwrap_or_default();
    let mut out = HashMap::new();
    for path in paths {
        let meta = std::fs::metadata(path).ok();
        let is_file = meta.as_ref().is_some_and(|m| m.is_file());
        let status = match status.get(path) {
            Some(s) => *s,
            None if meta.is_some() => FileStatus::Unchanged,
            None => continue,
        };
        let (plus, minus) = match (counts.get(path), status) {
            (Some(&(p, m)), _) => (p, m),
            (None, FileStatus::Added) if is_file => (line_count(path), Some(0)),
            _ => (None, None),
        };
        out.insert(
            path.clone(),
            FileFacts {
                status,
                plus,
                minus,
                is_file,
            },
        );
    }
    out
}

type Statuses = HashMap<PathBuf, FileStatus>;
type Counts = HashMap<PathBuf, (Option<u32>, Option<u32>)>;

/// Git's word on `paths`: each one's status (`status --porcelain`) and +/− against `HEAD`
/// (`diff --numstat`; none before the first commit). None: `root` is in no repo.
fn git_facts(git: &Path, root: &Path, paths: &[PathBuf]) -> Option<(Statuses, Counts)> {
    use fuxx_git::run::run_git;
    // Git names paths from the repo's top; `root` is `prefix` below it.
    let prefix = run_git(git, root, &["rev-parse", "--show-prefix"])?;
    let prefix = prefix.trim_end_matches('\n');
    let specs: Vec<String> = paths
        .iter()
        .filter_map(|p| p.strip_prefix(root).ok())
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|p| !p.is_empty())
        .collect();
    if specs.is_empty() {
        return Some(Default::default());
    }
    let back = |from_top: &str| from_top.strip_prefix(prefix).map(|rest| root.join(rest));
    let with = |head: &[&str]| -> Vec<String> {
        head.iter()
            .map(|s| s.to_string())
            .chain(["--".to_string()])
            .chain(specs.iter().cloned())
            .collect()
    };
    let args = with(&["status", "--porcelain=v1", "-z", "--untracked-files=all"]);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut statuses = Statuses::new();
    if let Some(out) = run_git(git, root, &args) {
        for (xy, path) in porcelain(&out) {
            let xy = xy.as_str();
            let status = if xy == "??" || xy.contains('A') {
                FileStatus::Added
            } else if xy.contains('D') {
                FileStatus::Deleted
            } else {
                FileStatus::Modified
            };
            if let Some(path) = back(&path) {
                statuses.insert(path, status);
            }
        }
    }
    let args = with(&["diff", "--numstat", "-z", "HEAD"]);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut counts = Counts::new();
    if let Some(out) = run_git(git, root, &args) {
        for entry in out.split('\0') {
            let mut parts = entry.splitn(3, '\t');
            let (Some(plus), Some(minus), Some(path)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if let Some(path) = back(path) {
                counts.insert(path, (plus.parse().ok(), minus.parse().ok()));
            }
        }
    }
    Some((statuses, counts))
}

/// `git status --porcelain=v1 -z`'s entries: each one's status (`M`, `??`, `R`…) and its path
/// from the repo's top (a rename's new path; its old one, which follows it, is skipped).
pub fn porcelain(out: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut entries = out.split('\0');
    while let Some(entry) = entries.next() {
        if entry.len() < 4 || !entry.is_char_boundary(3) {
            continue;
        }
        let (xy, path) = entry.split_at(3);
        let xy = xy.trim();
        if xy.starts_with('R') || xy.starts_with('C') {
            entries.next();
        }
        found.push((xy.to_string(), path.to_string()));
    }
    found
}

/// A text file's lines (a new file's `+`); none for one that can't be read as text.
fn line_count(path: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(path).ok()?;
    u32::try_from(text.lines().count()).ok()
}

/// The files `ledger`'s turn touched, as rows under their folders (each folder once, the top's
/// first, then case-blind; files by name): those it changed, those scripts touched and those it
/// only read, all in one grouping (chore 36: grouped apart, a folder came back once per kind);
/// those outside the project (`roots`, `project_roots`) apart, under their full folder.
pub fn files_list(
    ledger: &Ledger,
    facts: &HashMap<PathBuf, FileFacts>,
    roots: &[PathBuf],
) -> FilesList {
    let (scripted, read) = (
        kept_paths(&ledger.scripted, facts),
        kept_paths(&ledger.read, facts),
    );
    let rows = changed_rows(&ledger.changed, facts)
        .chain(plain_rows(&scripted, facts, How::Script))
        .chain(plain_rows(&read, facts, How::Read));
    let (inside, outside): (Vec<FileRow>, Vec<FileRow>) =
        rows.partition(|r| in_project(&r.path, roots));
    FilesList {
        inside: grouped(inside.into_iter(), roots),
        outside: grouped(outside.into_iter(), roots),
    }
}

/// The project's folders (chore 36): the tab's `cwd` without its `.` and `..`, and its real
/// path (`real`, read off the UI thread) when that differs: an agent may write either
/// (`/tmp/x` is `/private/tmp/x`).
pub fn project_roots(cwd: &Path, real: Option<&Path>) -> Vec<PathBuf> {
    let folder = crate::agent_steps::file_key(".", cwd);
    let mut roots = vec![folder];
    if let Some(real) = real
        && !roots.iter().any(|r| r == real)
    {
        roots.push(real.to_path_buf());
    }
    roots
}

/// Whether `path` is in the project (under one of its `roots`).
pub fn in_project(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|r| path.starts_with(r))
}

/// The files the turn changed, as rows. The ledger's own +/− win; `facts` fill what it doesn't
/// know, and give each its status.
fn changed_rows<'a>(
    changed: &'a [Changed],
    facts: &'a HashMap<PathBuf, FileFacts>,
) -> impl Iterator<Item = FileRow> + 'a {
    // A folder a command wrote into (`cp x dist/`) is no file (the review's Minor 7).
    let file = |c: &&Changed| {
        facts
            .get(&c.path)
            .is_none_or(|f| f.is_file || f.status == FileStatus::Deleted)
    };
    changed.iter().filter(file).map(|c| {
        let fact = facts.get(&c.path);
        let known = c.plus.is_some() || c.minus.is_some();
        let (plus, minus) = match fact {
            Some(f) if !known => (f.plus, f.minus),
            _ => (c.plus, c.minus),
        };
        FileRow {
            path: c.path.clone(),
            name: file_name(&c.path),
            how: How::Changed,
            // The turn changed it: committed since, it still reads M.
            status: match fact.map(|f| f.status) {
                None | Some(FileStatus::Unchanged) => FileStatus::Modified,
                Some(s) => s,
            },
            plus,
            minus,
        }
    })
}

/// `paths` (touched by scripts, or read) that are files, or files gone: a folder, or a path
/// named in a script's text with nothing there, is dropped. In their order, each once.
pub fn kept_paths(paths: &[PathBuf], facts: &HashMap<PathBuf, FileFacts>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for p in paths {
        let keep = facts
            .get(p)
            .is_some_and(|f| f.is_file || f.status == FileStatus::Deleted);
        if keep && !out.contains(p) {
            out.push(p.clone());
        }
    }
    out
}

/// `paths` as rows touched `how`, with no counts.
fn plain_rows<'a>(
    paths: &'a [PathBuf],
    facts: &'a HashMap<PathBuf, FileFacts>,
    how: How,
) -> impl Iterator<Item = FileRow> + 'a {
    paths.iter().map(move |p| {
        let fact = facts.get(p);
        // A script's file: git's counts (it says how much changed); a read file has none.
        let counts = fact.filter(|_| how == How::Script);
        FileRow {
            path: p.clone(),
            name: file_name(p),
            how,
            status: fact.map_or(FileStatus::Unchanged, |f| f.status),
            plus: counts.and_then(|f| f.plus),
            minus: counts.and_then(|f| f.minus),
        }
    })
}

/// How many files the turn changed, and their +/− summed (unknown counts as 0): its own changes,
/// and a script's files git says changed (your report: script edits went uncounted).
pub fn total(groups: &[Group]) -> (usize, u32, u32) {
    groups
        .iter()
        .flat_map(|g| &g.rows)
        .filter(|r| r.counts_as_changed())
        .fold((0, 0, 0), |(n, p, m), r| {
            (n + 1, p + r.plus.unwrap_or(0), m + r.minus.unwrap_or(0))
        })
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Rows under their folder relative to the project (`roots`; outside it: the folder as it is), each folder
/// once, in order case-blind with the top's (`""`) first, files by name.
fn grouped(rows: impl Iterator<Item = FileRow>, roots: &[PathBuf]) -> Vec<Group> {
    let mut by: std::collections::BTreeMap<(String, String), Vec<FileRow>> = Default::default();
    for row in rows {
        let parent = row.path.parent().unwrap_or(Path::new(""));
        let folder = roots
            .iter()
            .find_map(|r| parent.strip_prefix(r).ok())
            .unwrap_or(parent)
            .to_string_lossy()
            .into_owned();
        by.entry((folder.to_lowercase(), folder))
            .or_default()
            .push(row);
    }
    by.into_iter()
        .map(|((_, folder), mut rows)| {
            rows.sort_by(|a, b| a.name.cmp(&b.name));
            Group { folder, rows }
        })
        .collect()
}

#[cfg(test)]
#[path = "changed_files_tests.rs"]
mod tests;
