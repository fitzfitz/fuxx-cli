//! `cargo xtask size [BASE]`: the file-size budget (architecture rule 11, note 50). Against the
//! branch's merge base with BASE (default `master`), for `.rs` files under `crates/`, `src/` and
//! `xtask/`: a file ADDED on the branch fails over 800 lines and warns over 400; an existing file
//! that grew by more than 50 lines net fails (new logic goes in a new file). A file moved with
//! `git mv` is judged as the file it was (its growth against its old size), so moves never fail.
//! Test files (`tests.rs`, `*_tests.rs`, anything under `tests/`) are exempt.
//! Owns the rules and git's view of the branch; must not change any file.

use std::path::{Path, PathBuf};
use std::process::Command;

/// How a file changed on the branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChangeKind {
    Added,
    Modified,
    Renamed { from: PathBuf },
}

/// One changed `.rs` file and its line counts (before: at the merge base, for existing files).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    pub(crate) path: PathBuf,
    pub(crate) kind: ChangeKind,
    pub(crate) lines_before: Option<usize>,
    pub(crate) lines_after: usize,
}

/// What the budget says about one change; the string is the line printed after FAIL / WARN.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Ok,
    Warn(String),
    Fail(String),
}

/// A `git diff --name-status` entry this check cares about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Added,
    Modified,
    Renamed(PathBuf),
    Deleted,
}

pub(crate) fn judge(change: &Change) -> Verdict {
    if is_test_file(&change.path) {
        return Verdict::Ok;
    }
    let path = change.path.display();
    let after = change.lines_after;
    match (&change.kind, change.lines_before) {
        (ChangeKind::Added, _) | (_, None) => {
            if after > 800 {
                Verdict::Fail(format!("{path}: {after} lines (new file, cap 800)"))
            } else if after > 400 {
                Verdict::Warn(format!("{path}: {after} lines (new file, soft cap 400)"))
            } else {
                Verdict::Ok
            }
        }
        (_, Some(before)) => {
            let growth = after as i64 - before as i64;
            if growth > 50 {
                Verdict::Fail(format!(
                    "{path}: grew by {growth} lines (existing file, cap +50)"
                ))
            } else {
                Verdict::Ok
            }
        }
    }
}

/// `tests.rs`, `*_tests.rs`, or anything inside a `tests/` folder.
pub(crate) fn is_test_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name == "tests.rs"
        || name.ends_with("_tests.rs")
        || path
            .parent()
            .is_some_and(|dir| dir.components().any(|c| c.as_os_str() == "tests"))
}

/// Lines as `wc -l` counts them (newline characters).
pub(crate) fn count_lines(text: &str) -> usize {
    text.bytes().filter(|&b| b == b'\n').count()
}

/// `git diff --name-status -M` output → the `.rs` files added, modified, renamed or deleted
/// (other files dropped; a rename is listed under its new path).
pub(crate) fn parse_name_status(text: &str) -> Vec<(PathBuf, Status)> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let code = parts.next()?;
            let (path, status) = match code.chars().next()? {
                'A' | 'C' => (parts.next_back()?, Status::Added),
                'M' => (parts.next()?, Status::Modified),
                'R' => {
                    let from = parts.next()?;
                    (parts.next()?, Status::Renamed(PathBuf::from(from)))
                }
                'D' => (parts.next()?, Status::Deleted),
                _ => return None,
            };
            path.ends_with(".rs").then(|| (PathBuf::from(path), status))
        })
        .collect()
}

/// An added file whose path ends with a deleted one's (`crates/fuxx/src/a.rs` and `src/a.rs`) is
/// that file moved: git calls it delete + add when the move also cut most of its lines (tests
/// moved to a sibling). Deleted files are dropped.
pub(crate) fn pair_moves(entries: Vec<(PathBuf, Status)>) -> Vec<(PathBuf, Status)> {
    let deleted: Vec<PathBuf> = entries
        .iter()
        .filter(|(_, status)| *status == Status::Deleted)
        .map(|(path, _)| path.clone())
        .collect();
    entries
        .into_iter()
        .filter(|(_, status)| *status != Status::Deleted)
        .map(|(path, status)| match status {
            Status::Added => match deleted.iter().find(|old| path.ends_with(old)) {
                Some(old) => (path, Status::Renamed(old.clone())),
                None => (path, Status::Added),
            },
            other => (path, other),
        })
        .collect()
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn in_scope(path: &Path) -> bool {
    ["crates", "src", "xtask"]
        .iter()
        .any(|top| path.starts_with(top))
}

/// The branch's changes against `base`'s merge base, working tree and untracked files included.
fn changes(root: &Path, base: &str) -> Result<Vec<Change>, String> {
    let merge_base = git(root, &["merge-base", "HEAD", base])
        .ok_or_else(|| format!("no merge base with {base}"))?;
    let merge_base = merge_base.trim();
    let diff = git(
        root,
        &["diff", "--name-status", "-M", "-l99999", merge_base, "--"],
    )
    .ok_or("git diff failed")?;
    let mut entries = parse_name_status(&diff);
    let untracked = git(root, &["ls-files", "--others", "--exclude-standard"]).unwrap_or_default();
    entries.extend(
        untracked
            .lines()
            .filter(|p| p.ends_with(".rs"))
            .map(|p| (PathBuf::from(p), Status::Added)),
    );
    let entries = pair_moves(entries);
    let before = |path: &Path| {
        git(root, &["show", &format!("{merge_base}:{}", path.display())]).map(|t| count_lines(&t))
    };
    let mut out: Vec<Change> = entries
        .into_iter()
        .filter(|(path, _)| in_scope(path))
        .filter_map(|(path, status)| {
            let text = std::fs::read(root.join(&path)).ok()?;
            let lines_after = count_lines(&String::from_utf8_lossy(&text));
            let (kind, lines_before) = match status {
                Status::Added | Status::Deleted => (ChangeKind::Added, None),
                Status::Modified => (ChangeKind::Modified, before(&path)),
                Status::Renamed(from) => {
                    let lines = before(&from);
                    (ChangeKind::Renamed { from }, lines)
                }
            };
            Some(Change {
                path,
                kind,
                lines_before,
                lines_after,
            })
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out.dedup_by(|a, b| a.path == b.path);
    Ok(out)
}

/// Runs the check; the process's exit code (1 on any FAIL).
pub(crate) fn run(base: &str) -> i32 {
    let root = crate::repo_root();
    let changes = match changes(&root, base) {
        Ok(changes) => changes,
        Err(err) => {
            eprintln!("size: {err}");
            return 1;
        }
    };
    let mut failed = false;
    for change in &changes {
        match judge(change) {
            Verdict::Ok => {}
            Verdict::Warn(line) => println!("WARN {line}"),
            Verdict::Fail(line) => {
                println!("FAIL {line}");
                failed = true;
            }
        }
    }
    if failed {
        1
    } else {
        println!("file sizes ok");
        0
    }
}

#[cfg(test)]
#[path = "size_tests.rs"]
mod tests;
