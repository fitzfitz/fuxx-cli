//! Git and folder lookups for the right sidebar and file tabs (M11g): the repo root, the status
//! marks, the ignored files, a file's changed lines against HEAD, and a folder's listing.
//!
//! git runs the way `git_branch` runs it (`run_git`: no prompt, no index lock, 2 s cap, no
//! terminal). These are blocking: callers run them on the background executor. Read-only.
//!
//! Status marks (porcelain v1, `-z`; X is the index column, Y the work tree's): `M` or `T` in
//! either column is Modified; `A` or `??` is Added; `D` is Deleted; `R` or `C` is Added for the
//! new path (the old path of a rename is not marked). A merge conflict (a `U` in either column,
//! or `AA`/`DD`) is Modified: a change in progress. Anything else is Modified; `!!` is skipped.
//!
//! Paths are returned as git prints them (`-z`, so never quoted), not normalised: on macOS git
//! stores and prints precomposed (NFC) names (`core.precomposeunicode`), so a caller comparing
//! them with on-disk names (which may be decomposed) should normalise both.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::git_branch::{run_git, run_git_bytes, run_git_outcome, run_git_stdin_outcome};
use crate::highlight::{PLAIN_ABOVE, REFUSE_ABOVE, Viewable, classify};
use fuxx_base::proc::Ran;

/// A file's git state, as the tree marks it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Modified,
    Added,
    Deleted,
}

/// A line's state against HEAD, as the change bar shows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineChange {
    Added,
    Changed,
    /// Lines were removed just after this (1-based) line; 0 is above the first line.
    DeletedAfter,
}

/// A folder's entry, for the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
}

/// The repo's top folder holding `dir` (`Some(Some(top))`), telling "not a repo" (git says
/// so: `Some(None)`) from no answer (git failed, took longer than the cap, or couldn't run:
/// None, to ask again later).
pub fn repo_root_at(git: &Path, dir: &Path) -> Option<Option<PathBuf>> {
    match run_git_outcome(git, dir, &["rev-parse", "--show-toplevel"]) {
        Ran::Exited(Some(0), out) => {
            let top = out.trim_end_matches('\n');
            Some((!top.is_empty()).then(|| PathBuf::from(top)))
        }
        // git's "fatal: not a git repository".
        Ran::Exited(Some(128), _) => Some(None),
        _ => None,
    }
}

/// The size in bytes of `rel`'s blob in HEAD (`git cat-file -s HEAD:<rel>`): `Some(None)` when
/// it isn't there (untracked, or no commits yet), None when git failed or took longer than the
/// cap. Blocking.
pub fn head_size(git: &Path, root: &Path, rel: &Path) -> Option<Option<u64>> {
    let object = format!("HEAD:{}", rel.to_string_lossy());
    match run_git_outcome(git, root, &["cat-file", "-s", &object]) {
        Ran::Exited(Some(0), out) => out.trim().parse().ok().map(Some),
        Ran::Exited(Some(_), _) => Some(None),
        _ => None,
    }
}

/// `git status --porcelain=v1 -z`'s entries (`XY path\0`; a rename or copy is followed by its
/// old path, which is skipped) as marks; see the module note for the mapping.
pub fn parse_porcelain(z: &[u8]) -> Vec<(PathBuf, Mark)> {
    let mut out = Vec::new();
    let mut entries = z.split(|&b| b == 0);
    while let Some(entry) = entries.next() {
        if entry.len() < 4 || entry[2] != b' ' {
            continue;
        }
        let (x, y) = (entry[0], entry[1]);
        let moved = matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C');
        if moved {
            entries.next();
        }
        let mark = match (x, y) {
            (b'!', b'!') => continue,
            (b'?', b'?') => Mark::Added,
            _ if moved => Mark::Added,
            (b'U', _) | (_, b'U') | (b'A', b'A') | (b'D', b'D') => Mark::Modified,
            (b'D', _) | (_, b'D') => Mark::Deleted,
            (b'A', _) => Mark::Added,
            _ => Mark::Modified,
        };
        out.push((PathBuf::from(OsStr::from_bytes(&entry[3..])), mark));
    }
    out
}

/// M11v: `git status --porcelain=v1 -z`'s entries split by side (path, mark, staged,
/// untracked): X (the index) not ` `/`?`
/// is a staged entry with X's mark; Y (the work tree) not ` ` is an unstaged one with Y's
/// mark; `??` is unstaged Added; a conflict (`U`, `AA`, `DD`) is one unstaged Modified;
/// `!!` is skipped. A rename or copy's old path is skipped (`--no-renames` asks for none).
pub fn parse_sides(z: &[u8]) -> Vec<(PathBuf, Mark, bool, bool)> {
    let side = |c: u8| match c {
        b'A' => Mark::Added,
        b'D' => Mark::Deleted,
        _ => Mark::Modified,
    };
    let mut out = Vec::new();
    let mut entries = z.split(|&b| b == 0);
    while let Some(entry) = entries.next() {
        if entry.len() < 4 || entry[2] != b' ' {
            continue;
        }
        let (x, y) = (entry[0], entry[1]);
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            entries.next();
        }
        let path = PathBuf::from(OsStr::from_bytes(&entry[3..]));
        match (x, y) {
            (b'!', b'!') => {}
            (b'?', b'?') => out.push((path, Mark::Added, false, true)),
            (b'U', _) | (_, b'U') | (b'A', b'A') | (b'D', b'D') => {
                out.push((path, Mark::Modified, false, false))
            }
            _ => {
                if x != b' ' {
                    out.push((path.clone(), side(x), true, false));
                }
                if y != b' ' {
                    out.push((path, side(y), false, false));
                }
            }
        }
    }
    out
}

/// The repo's changed files (paths relative to `root`, a folder of untracked files as one
/// entry); the caller marks their parent folders. None when git fails or takes longer than the
/// cap: no answer, not "nothing changed" (the caller keeps the marks it has).
pub fn status(git: &Path, root: &Path) -> Option<HashMap<PathBuf, Mark>> {
    run_git(git, root, &["status", "--porcelain=v1", "-z"])
        .map(|out| parse_porcelain(out.as_bytes()).into_iter().collect())
}

/// Which of `rel` (paths relative to `root`) git ignores, in one `check-ignore --stdin` call
/// (`ignored_answer`). None when git fails or takes longer than the cap.
pub fn ignored(git: &Path, root: &Path, rel: &[PathBuf]) -> Option<HashSet<PathBuf>> {
    if rel.is_empty() {
        return Some(HashSet::new());
    }
    let mut input = Vec::new();
    for path in rel {
        input.extend_from_slice(path.as_os_str().as_bytes());
        input.push(0);
    }
    ignored_answer(run_git_stdin_outcome(
        git,
        root,
        &["check-ignore", "-z", "--stdin"],
        &input,
    ))
}

/// `check-ignore -z`'s answer: exit 0 lists the ignored paths; exit 1 is its normal "none of
/// them are"; anything else (an error, the cap, a signal) is no answer.
pub fn ignored_answer(ran: Ran) -> Option<HashSet<PathBuf>> {
    match ran {
        Ran::Exited(Some(0), out) => Some(
            out.split('\0')
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .collect(),
        ),
        Ran::Exited(Some(1), _) => Some(HashSet::new()),
        _ => None,
    }
}

/// A yes-or-no question to git (`rev-parse --verify -q`, `ls-files --error-unmatch`): exit 0
/// is yes, 1 is no; anything else (an error, the cap) is no answer.
fn yes_or_no(ran: Ran) -> Option<bool> {
    match ran {
        Ran::Exited(Some(0), _) => Some(true),
        Ran::Exited(Some(1), _) => Some(false),
        _ => None,
    }
}

/// A `-U0` diff's hunks as per-line changes (1-based new line numbers). For `@@ -a,b +c,d @@`
/// (a count left out is 1): b = 0 is d Added lines from c; d = 0 is a deletion after line c;
/// else min(b, d) Changed lines from c, then the rest of d Added.
pub fn parse_hunks(diff: &str) -> Vec<(usize, LineChange)> {
    fn range(part: &str) -> Option<(usize, usize)> {
        let part = part.get(1..)?;
        match part.split_once(',') {
            Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
            None => Some((part.parse().ok()?, 1)),
        }
    }
    let mut out = Vec::new();
    for line in diff.lines().filter(|l| l.starts_with("@@ ")) {
        let mut parts = line.split(' ').skip(1);
        let (Some(old), Some(new)) = (parts.next(), parts.next()) else {
            continue;
        };
        let (Some((_, b)), Some((c, d))) = (range(old), range(new)) else {
            continue;
        };
        if d == 0 {
            out.push((c, LineChange::DeletedAfter));
            continue;
        }
        let changed = b.min(d);
        for i in 0..d {
            let kind = if i < changed {
                LineChange::Changed
            } else {
                LineChange::Added
            };
            out.push((c + i, kind));
        }
    }
    out
}

/// Whether `root` is a work tree (else None), has a `HEAD`, and tracks `rel` (in the index, or
/// in HEAD and gone from the disk: a staged deletion): the questions
/// `line_changes` and `file_diff` share. None too when git fails or takes longer than the cap.
/// Names are literal, not pathspecs (`*`, `[`, a leading `:`).
fn head_and_tracked(git: &Path, root: &Path, rel: &Path) -> Option<(bool, bool)> {
    let inside = run_git(git, root, &["rev-parse", "--is-inside-work-tree"])?;
    (inside.trim() == "true").then_some(())?;
    let path = rel.to_string_lossy();
    let has_head = yes_or_no(run_git_outcome(
        git,
        root,
        &["rev-parse", "--verify", "-q", "HEAD"],
    ))?;
    let in_index = yes_or_no(run_git_outcome(
        git,
        root,
        &[
            "--literal-pathspecs",
            "ls-files",
            "--error-unmatch",
            "--",
            &path,
        ],
    ))?;
    // A staged deletion (`git rm`, a `git mv`'s old path) is out of the index and off the disk
    // but still in HEAD: tracked, so its diff is its old lines, all removed. Still on disk
    // (`git rm --cached`), it is untracked: all added.
    // (A dangling symlink is still on disk: `symlink_metadata`, not `exists`.)
    let on_disk = root.join(rel).symlink_metadata().is_ok();
    let tracked = in_index || (has_head && !on_disk && head_size(git, root, rel)?.is_some());
    Some((has_head, tracked))
}

/// `rel`'s (relative to `root`) lines changed on disk against HEAD. An untracked file, or any
/// file in a repo with no commits, has every line Added (only a plain file, at most
/// `REFUSE_ABOVE` bytes: else no bars). None outside a repo, or when git fails or takes longer
/// than the cap: no answer, not "nothing changed" (the caller keeps the bars it has).
pub fn line_changes(git: &Path, root: &Path, rel: &Path) -> Option<LineChanges> {
    let (has_head, tracked) = head_and_tracked(git, root, rel)?;
    let path = rel.to_string_lossy();
    if !has_head || !tracked {
        let lines = all_added(&root.join(rel));
        return Some(LineChanges {
            added: lines.len(),
            removed: 0,
            new: true,
            lines,
        });
    }
    let diff = run_git(
        git,
        root,
        &[
            "--literal-pathspecs",
            "diff",
            "HEAD",
            "-U0",
            "--no-color",
            "--no-ext-diff",
            "--",
            &path,
        ],
    )?;
    let (added, removed) = hunk_counts(&diff);
    Some(LineChanges {
        lines: parse_hunks(&diff),
        added,
        removed,
        new: false,
    })
}

/// A file's changes against HEAD: the per-line marks and the counts for the header chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineChanges {
    pub lines: Vec<(usize, LineChange)>,
    pub added: usize,
    pub removed: usize,
    /// Untracked, or no commits yet: every line is added.
    pub new: bool,
}

/// (added, removed) lines of a `-U0` diff: the sum of the new and old counts in its
/// `@@ -a,b +c,d @@` headers (a count left out is 1).
pub fn hunk_counts(diff: &str) -> (usize, usize) {
    let count = |part: &str| -> Option<usize> {
        match part.get(1..)?.split_once(',') {
            Some((_, n)) => n.parse().ok(),
            None => part.get(1..)?.parse::<usize>().ok().map(|_| 1),
        }
    };
    let mut totals = (0, 0);
    for line in diff.lines().filter(|l| l.starts_with("@@ ")) {
        let mut parts = line.split(' ').skip(1);
        if let (Some(old), Some(new)) = (parts.next(), parts.next())
            && let (Some(b), Some(d)) = (count(old), count(new))
        {
            totals.0 += d;
            totals.1 += b;
        }
    }
    totals
}

/// What git says about one file's change against the last commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileDiff {
    /// `git diff HEAD`'s output (empty: the file is unchanged).
    Unified(String),
    /// Untracked, or no commits yet: the whole file is new (the caller reads it from disk).
    AllAdded,
    Binary,
}

/// `rel`'s (relative to `root`) whole diff against HEAD with `context` lines around each hunk.
/// Blocking: call it from background work. None outside a repo, or when git fails or takes
/// longer than the cap (no answer, not "unchanged"). Non-UTF-8 text is decoded lossily. A `Binary files …` line with no hunk is
/// `Binary`.
pub fn file_diff(git: &Path, root: &Path, rel: &Path, context: usize) -> Option<FileDiff> {
    let (has_head, tracked) = head_and_tracked(git, root, rel)?;
    if !has_head || !tracked {
        return Some(FileDiff::AllAdded);
    }
    let path = rel.to_string_lossy();
    let unified = format!("-U{context}");
    // Bytes, decoded lossily: a Latin-1 byte in the file must not hide its whole diff.
    // `--no-textconv`: the rows are the file's own lines, not a converter's text.
    let out = run_git_bytes(
        git,
        root,
        &[
            "--literal-pathspecs",
            "diff",
            "HEAD",
            &unified,
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--",
            &path,
        ],
    )
    .success()?;
    let out = String::from_utf8_lossy(&out).into_owned();
    let hunks = out.lines().any(|l| l.starts_with("@@ "));
    if !hunks && out.lines().any(|l| l.starts_with("Binary files ")) {
        return Some(FileDiff::Binary);
    }
    Some(FileDiff::Unified(out))
}

/// Every line of the file at `path` Added: only a plain file (never a FIFO or a device, which
/// could block), read through a bound; past `REFUSE_ABOVE` bytes, or unreadable, no bars.
fn all_added(path: &Path) -> Vec<(usize, LineChange)> {
    use std::io::Read;
    if !path.is_file() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path)
        .and_then(|file| file.take(REFUSE_ABOVE + 1).read_to_end(&mut bytes));
    if read.is_err() || bytes.len() as u64 > REFUSE_ABOVE {
        return Vec::new();
    }
    let lines = bytes.iter().filter(|&&b| b == b'\n').count()
        + usize::from(bytes.last().is_some_and(|&b| b != b'\n'));
    (1..=lines).map(|n| (n, LineChange::Added)).collect()
}

/// A changed file's line counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counts {
    Lines {
        added: u32,
        removed: u32,
    },
    Binary,
    /// Not counted: too large, not a plain file, past the per-refresh budget, or git said nothing.
    Unknown,
}

/// A file changed since the last commit (`path` relative to the repo root). `folder`: the
/// entry is a folder (`?? vendor/x/`, a nested repo, or a submodule): listed, but no diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub path: PathBuf,
    pub mark: Mark,
    pub counts: Counts,
    pub folder: bool,
    /// M11v: the staged part (in the index), else the unstaged part (the work tree's). A file
    /// staged and then edited again is two entries.
    pub staged: bool,
    /// Not in the index at all (`??`): reverting it deletes it. A `git add -N` file is Added
    /// but not untracked.
    pub untracked: bool,
}

/// The changed files, sorted, at most `CHANGES_CAP`; `more` is how many were left out.
/// `counts_failed`: `git diff --numstat` failed or was slow (the tracked entries' counts are
/// `Unknown`), so the panel waits longer before asking again (`back_off`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangeList {
    pub entries: Vec<Change>,
    pub more: usize,
    pub counts_failed: bool,
}

/// Most rows a `ChangeList` holds.
pub const CHANGES_CAP: usize = 1_000;
/// Most files counted from disk (untracked, or before the first commit) per `changes` call.
pub const COUNT_FILES_MAX: usize = 200;

/// `git diff --numstat -z`'s entries (`added\tremoved\tpath\0`, split on the first two tabs
/// only, so a path may hold one) as counts; `-\t-` is a binary file. Malformed entries are
/// skipped.
pub fn parse_numstat(z: &[u8]) -> HashMap<PathBuf, Counts> {
    let mut out = HashMap::new();
    for entry in z.split(|&b| b == 0) {
        let mut parts = entry.splitn(3, |&b| b == b'\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        let number = |b: &[u8]| std::str::from_utf8(b).ok()?.parse::<u32>().ok();
        let counts = if added == b"-" && removed == b"-" {
            Counts::Binary
        } else if let (Some(added), Some(removed)) = (number(added), number(removed)) {
            Counts::Lines { added, removed }
        } else {
            continue;
        };
        out.insert(PathBuf::from(OsStr::from_bytes(path)), counts);
    }
    out
}

/// The lines of the plain file at `path`, all counted as added (it is new). Blocking. Only a
/// plain file (never a FIFO or a device, which could block), read through a bound: `Binary`
/// with a NUL in its first 8 KB, `Unknown` past `PLAIN_ABOVE` bytes or when unreadable.
pub fn count_lines(path: &Path) -> Counts {
    use std::io::Read;
    if !path.is_file() {
        return Counts::Unknown;
    }
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path)
        .and_then(|file| file.take(PLAIN_ABOVE + 1).read_to_end(&mut bytes));
    if read.is_err() {
        return Counts::Unknown;
    }
    match classify(bytes.len() as u64, &bytes[..bytes.len().min(8 * 1024)]) {
        Viewable::Refuse => Counts::Binary,
        Viewable::PlainTooLarge => Counts::Unknown,
        Viewable::Text => {
            let lines = bytes.iter().filter(|&&b| b == b'\n').count()
                + usize::from(bytes.last().is_some_and(|&b| b != b'\n'));
            Counts::Lines {
                added: u32::try_from(lines).unwrap_or(u32::MAX),
                removed: 0,
            }
        }
    }
}

/// The changes' counts: from `numstat` when it has the file; else, for an Added (untracked or
/// new) file or before the first commit, counted from disk by `count` (`COUNT_FILES_MAX` per
/// call, then `Unknown`); else `Unknown`. A failed `numstat` is None.
fn assemble(
    marks: Vec<(PathBuf, Mark, bool, bool)>,
    staged_numstat: Option<HashMap<PathBuf, Counts>>,
    unstaged_numstat: Option<HashMap<PathBuf, Counts>>,
    fresh: bool,
    mut count: impl FnMut(&Path) -> Counts,
) -> Vec<Change> {
    let mut counted = 0;
    marks
        .into_iter()
        .map(|(path, mark, staged, untracked)| {
            let numstat = if staged {
                &staged_numstat
            } else {
                &unstaged_numstat
            };
            let counts = match numstat.as_ref().and_then(|n| n.get(&path)) {
                Some(&counts) => counts,
                None if mark == Mark::Added || fresh => {
                    if counted < COUNT_FILES_MAX {
                        counted += 1;
                        count(&path)
                    } else {
                        Counts::Unknown
                    }
                }
                None => Counts::Unknown,
            };
            Change {
                path,
                mark,
                counts,
                folder: false,
                staged,
                untracked,
            }
        })
        .collect()
}

/// The files changed since the last commit, with their line counts. Blocking: call it from
/// background work. None outside a repo, or when git fails or takes longer than the cap (no
/// answer, not "nothing changed"). A failed `numstat` with a good status leaves the tracked
/// entries' counts `Unknown` and the list `counts_failed`.
pub fn changes(git: &Path, root: &Path) -> Option<ChangeList> {
    let status = run_git(
        git,
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--no-renames",
        ],
    )?;
    let mut marks = parse_sides(status.as_bytes());
    // M11v: the staged entries first, then the rest, each by path.
    marks.sort_by_cached_key(|(path, _, staged, _)| {
        (
            !*staged,
            path.to_string_lossy().to_lowercase(),
            path.clone(),
        )
    });
    let more = marks.len().saturating_sub(CHANGES_CAP);
    marks.truncate(CHANGES_CAP);
    // `fresh`: no commits yet, so there is no diff and every file is new. An unknown HEAD
    // probe (git failed) is not fresh: it falls through to `diff HEAD`, which fails the same way
    // and leaves the tracked entries' counts `Unknown`.
    let fresh = match yes_or_no(run_git_outcome(
        git,
        root,
        &["rev-parse", "--verify", "-q", "HEAD"],
    )) {
        Some(has_head) => !has_head,
        None => false,
    };
    // The staged parts against HEAD (`--cached`), the unstaged against the index. Before the
    // first commit the staged parts are counted from disk.
    let numstat = |cached: bool| {
        let mut args = vec!["diff"];
        if cached {
            args.push("--cached");
        }
        args.extend([
            "--numstat",
            "-z",
            "--no-renames",
            "--no-color",
            "--no-ext-diff",
        ]);
        run_git(git, root, &args).map(|out| parse_numstat(out.as_bytes()))
    };
    let staged = if fresh {
        Some(HashMap::new())
    } else {
        numstat(true)
    };
    let unstaged = numstat(false);
    let mut list = change_list(marks, more, staged, unstaged, fresh, |path| {
        count_lines(&root.join(path))
    });
    for change in &mut list.entries {
        change.folder = is_folder_entry(root, &change.path);
    }
    Some(list)
}

/// Whether status's entry `rel` is a folder: git's `?? vendor/x/` (a trailing `/`: a nested
/// repo), or a folder on disk (a submodule). A symlink to a folder isn't: git keeps the link.
fn is_folder_entry(root: &Path, rel: &Path) -> bool {
    rel.as_os_str().as_bytes().ends_with(b"/")
        || std::fs::symlink_metadata(root.join(rel)).is_ok_and(|m| m.is_dir())
}

/// The list from status's `marks` (`more` left out) and numstat's answer (None: it failed or
/// was slow, flagged `counts_failed`), counted as `assemble` does.
fn change_list(
    marks: Vec<(PathBuf, Mark, bool, bool)>,
    more: usize,
    staged_numstat: Option<HashMap<PathBuf, Counts>>,
    unstaged_numstat: Option<HashMap<PathBuf, Counts>>,
    fresh: bool,
    count: impl FnMut(&Path) -> Counts,
) -> ChangeList {
    ChangeList {
        counts_failed: staged_numstat.is_none() || unstaged_numstat.is_none(),
        entries: assemble(marks, staged_numstat, unstaged_numstat, fresh, count),
        more,
    }
}

/// `dir`'s entries: folders first, then files, each case-insensitive by name; `.git` left out.
/// At most `cap` are returned; the second value is how many were left out. A symlink to a
/// folder counts as a folder. Unreadable: empty.
pub fn list_dir(dir: &Path, cap: usize) -> (Vec<DirEntry>, usize) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return (Vec::new(), 0);
    };
    let mut entries: Vec<DirEntry> = read
        .filter_map(Result::ok)
        .filter(|e| e.file_name() != ".git")
        .map(|e| DirEntry {
            name: e.file_name().to_string_lossy().into_owned(),
            is_dir: e.file_type().is_ok_and(|t| t.is_dir())
                || (e.file_type().is_ok_and(|t| t.is_symlink()) && e.path().is_dir()),
        })
        .collect();
    entries.sort_by_cached_key(|e| (!e.is_dir, e.name.to_lowercase(), e.name.clone()));
    let more = entries.len().saturating_sub(cap);
    entries.truncate(cap);
    (entries, more)
}

#[cfg(test)]
#[path = "git_status_tests.rs"]
mod tests;
