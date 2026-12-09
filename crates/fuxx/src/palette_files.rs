//! The ⌘K palette's Files source: the followed terminal's files, listed with git (or, outside a
//! repo, a bounded walk) and ranked for the query, all off the UI thread (M11j).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::file_tree::nfc;
use crate::git_branch::{find_git, run_git_bytes};
use crate::palette_items::FileHit;
use crate::palette_match::fuzzy_path;
use crate::right_sidebar::{back_off, find_root};
use fuxx_base::proc::Ran;

/// The most files kept from a listing; `Listed::more` counts the rest.
pub const FILES_CAP: usize = 50_000;
/// A walk (outside a repo) stops at this many files, this many folders deep, or this long.
pub const WALK_FILES: usize = 20_000;
pub const WALK_DEPTH: usize = 12;
pub const WALK_TIME: Duration = Duration::from_secs(2);
/// A listing is asked again once it is this old.
pub const FRESH: Duration = Duration::from_secs(10);
/// `rank_files` looks at the shared generation every this many paths.
pub const CANCEL_EVERY: usize = 1_024;
/// The folders (listings) kept; the oldest goes first.
const KEPT: usize = 4;

/// A folder's files from its root, sorted, and how many more there were past the cap.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub paths: Vec<String>,
    pub more: usize,
    /// It came from the walk (not git), so a cut-short one says so differently.
    pub walked: bool,
}

/// `git ls-files -z` output: NUL-separated, empty pieces skipped, lossy UTF-8, NFC.
pub fn parse_z(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|b| *b == 0)
        .filter(|piece| !piece.is_empty())
        .map(|piece| nfc(&String::from_utf8_lossy(piece)))
        .collect()
}

/// The repo at `root`'s files: tracked and untracked-not-ignored, minus the deleted ones;
/// sorted, at most `FILES_CAP`. Blocking. None when either git call fails or hits its cap.
pub fn list_repo(git: &Path, root: &Path) -> Option<Listed> {
    list_repo_with(git, root, FILES_CAP)
}

pub(crate) fn list_repo_with(git: &Path, root: &Path, cap: usize) -> Option<Listed> {
    let out = |args: &[&str]| match run_git_bytes(git, root, args) {
        Ran::Exited(Some(0), bytes) => Some(bytes),
        _ => None,
    };
    let all = out(&[
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ])?;
    let deleted = out(&["ls-files", "-z", "--deleted"])?;
    Some(assemble(&all, &deleted, cap))
}

/// The two `ls-files -z` outputs as a listing: the deleted subtracted, deduped (a conflicted
/// path is listed once per stage), sorted, cut at `cap`.
fn assemble(all: &[u8], deleted: &[u8], cap: usize) -> Listed {
    let deleted: HashSet<String> = parse_z(deleted).into_iter().collect();
    let mut paths: Vec<String> = parse_z(all)
        .into_iter()
        .filter(|p| !deleted.contains(p))
        .collect();
    paths.sort_unstable();
    paths.dedup();
    let more = paths.len().saturating_sub(cap);
    paths.truncate(cap);
    Listed {
        paths,
        more,
        walked: false,
    }
}

/// A breadth-first walk of `root` for a folder that isn't a repo: dot-folders skipped (and, in
/// the home folder and at `/`, the folders `skipped` names), symlinked folders not followed (so
/// no loops), and stopped at `max_files` files, `max_depth` folders deep or `max_time`. `more` is
/// non-zero when files were left out by the file or time cap.
pub fn walk(root: &Path, max_files: usize, max_depth: usize, max_time: Duration) -> Listed {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    walk_with_home(root, home.as_deref(), max_files, max_depth, max_time)
}

/// The home folder's folders the walk never enters: Library, and those macOS asks permission
/// to read (a walk into them would put its dialog up, in fuxx's name).
const HOME_SKIPPED: [&str; 7] = [
    "Library",
    "Desktop",
    "Documents",
    "Downloads",
    "Pictures",
    "Movies",
    "Music",
];
/// The disk's (`/`) folders the walk never enters: the system's, other disks', devices.
const ROOT_SKIPPED: [&str; 8] = [
    "Volumes",
    "System",
    "dev",
    "private",
    "Library",
    "Applications",
    "cores",
    "opt",
];

/// Whether the walk skips folder `name` in the folder it is reading: the home folder
/// (`at_home`) or the disk's top (`at_fs_root`). A terminal inside one of them is still walked:
/// its root is that folder, not home.
fn skipped(name: &std::ffi::OsStr, at_home: bool, at_fs_root: bool) -> bool {
    (at_home && HOME_SKIPPED.iter().any(|s| name == *s))
        || (at_fs_root && ROOT_SKIPPED.iter().any(|s| name == *s))
}

/// How many entries the walk reads between looks at the clock.
const WALK_CLOCK_EVERY: usize = 256;

/// `walk`, with `home` as the folder whose `HOME_SKIPPED` folders are skipped, whether the walk
/// starts there or reaches it from above (a walk of `/` or `/Users`).
pub(crate) fn walk_with_home(
    root: &Path,
    home: Option<&Path>,
    max_files: usize,
    max_depth: usize,
    max_time: Duration,
) -> Listed {
    let started = Instant::now();
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    // From the real root, every folder queued is a real path too (links aren't entered), so
    // the home folder is found by a plain comparison.
    let real_root = real(root);
    let real_home = home.map(real);
    let mut paths: Vec<String> = Vec::new();
    let mut more = 0;
    let mut seen = 0usize;
    let mut queue: VecDeque<(PathBuf, String, usize)> = VecDeque::new();
    queue.push_back((real_root, String::new(), 0));
    'dirs: while let Some((dir, rel, depth)) = queue.pop_front() {
        if started.elapsed() >= max_time {
            more = more.max(1);
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let at_home = real_home.as_deref() == Some(dir.as_path());
        let at_fs_root = depth == 0 && dir == Path::new("/");
        for entry in entries.flatten() {
            seen += 1;
            if seen.is_multiple_of(WALK_CLOCK_EVERY) && started.elapsed() >= max_time {
                more = more.max(1);
                break 'dirs;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let raw = entry.file_name();
            let is_file = if kind.is_dir() {
                let hidden = raw.as_encoded_bytes().first() == Some(&b'.');
                if depth < max_depth && !hidden && !skipped(&raw, at_home, at_fs_root) {
                    let name = nfc(&raw.to_string_lossy());
                    queue.push_back((entry.path(), format!("{rel}{name}/"), depth + 1));
                }
                false
            } else if kind.is_symlink() {
                // A link to a file is a file; a link to a folder is never entered.
                std::fs::metadata(entry.path()).is_ok_and(|m| m.is_file())
            } else {
                kind.is_file()
            };
            if !is_file {
                continue;
            }
            if paths.len() >= max_files {
                more = more.max(1);
                break 'dirs;
            }
            paths.push(format!("{rel}{}", nfc(&raw.to_string_lossy())));
        }
    }
    paths.sort_unstable();
    paths.dedup();
    Listed {
        paths,
        more,
        walked: true,
    }
}

/// The folder to list for a terminal: what it last reported itself (OSC 7, the freshest), else
/// where the places last found it, else the folder it started in (never for an SSH terminal:
/// that one is this Mac's); and whether it is an SSH terminal (its files aren't listed, but it
/// is still one).
pub fn choose_folder(
    reported: Option<PathBuf>,
    found: Option<&Path>,
    project: Option<&Path>,
    ssh: bool,
) -> Option<(PathBuf, bool)> {
    let reported = reported.or_else(|| found.map(Path::to_path_buf));
    if ssh {
        // The folder it started in is this Mac's, not the remote one's.
        return Some((reported.unwrap_or_default(), true));
    }
    reported
        .or_else(|| project.map(Path::to_path_buf))
        .map(|f| (f, false))
}

/// A folder's files as asked for, with the root they are relative to.
#[derive(Clone, Debug, PartialEq)]
pub struct FilesAnswer {
    pub folder: PathBuf,
    pub root: PathBuf,
    /// None: it is a repo and git gave no (complete) answer.
    pub listed: Option<Listed>,
}

/// `folder`'s files: its root by `find_root`, then git in a repo, else the walk. Blocking. None
/// when `find_root` had no answer.
pub fn list_files(folder: &Path) -> Option<FilesAnswer> {
    let (root, in_repo, _) = find_root(folder)?;
    let listed = if in_repo {
        find_git().and_then(|git| list_repo(&git, &root))
    } else {
        Some(walk(&root, WALK_FILES, WALK_DEPTH, WALK_TIME))
    };
    Some(FilesAnswer {
        folder: folder.to_path_buf(),
        root,
        listed,
    })
}

/// A folder's last listing.
#[derive(Clone, Debug)]
pub struct CachedFiles {
    pub root: PathBuf,
    pub paths: Arc<Vec<String>>,
    pub more: usize,
    /// The list came from the walk (not git).
    pub walked: bool,
    pub failed: bool,
    pub listed_at: Instant,
    /// How long after `listed_at` it is asked again: `FRESH`, or the back-off after a failure.
    pub wait: Duration,
}

/// The listings a window has, one running at a time.
#[derive(Default)]
pub struct PaletteFiles {
    listings: HashMap<PathBuf, CachedFiles>,
    running: bool,
    /// Nothing is listed (the screenshots give their listings themselves).
    pub frozen: bool,
}

impl PaletteFiles {
    /// Whether to list `folder` now: nothing running, and no listing (`get`), a failed one, or
    /// one older than `FRESH`.
    pub fn due(&self, folder: &Path, now: Instant) -> bool {
        !self.running
            && self
                .get(folder)
                .is_none_or(|c| now.saturating_duration_since(c.listed_at) >= c.wait)
    }

    pub fn started(&mut self, _folder: &Path) {
        self.running = true;
    }

    pub fn finished(&mut self, folder: &Path, answer: Option<FilesAnswer>, now: Instant) {
        self.running = false;
        let cached = match answer {
            Some(FilesAnswer {
                root,
                listed: Some(l),
                ..
            }) => CachedFiles {
                root,
                paths: Arc::new(l.paths),
                more: l.more,
                walked: l.walked,
                failed: false,
                listed_at: now,
                wait: FRESH,
            },
            other => {
                // 2 s after a first failure, then 4, 8, 16, 30 s.
                let wait = match self.listings.get(folder) {
                    Some(c) if c.failed => back_off(c.wait, false),
                    _ => back_off(Duration::from_secs(1), false),
                };
                CachedFiles {
                    root: other.map(|a| a.root).unwrap_or_default(),
                    paths: Arc::new(Vec::new()),
                    more: 0,
                    walked: false,
                    failed: true,
                    listed_at: now,
                    wait,
                }
            }
        };
        if self.listings.len() >= KEPT && !self.listings.contains_key(folder) {
            let oldest = self
                .listings
                .iter()
                .min_by_key(|(_, c)| c.listed_at)
                .map(|(f, _)| f.clone());
            if let Some(oldest) = oldest {
                self.listings.remove(&oldest);
            }
        }
        self.listings.insert(folder.to_path_buf(), cached);
    }

    /// `folder`'s listing: its own, else the freshest repo listing (git's, not failed) whose
    /// root it is inside (a `cd src` in a listed repo isn't listed again until that one is
    /// older than `FRESH`).
    pub fn get(&self, folder: &Path) -> Option<&CachedFiles> {
        self.listings.get(folder).or_else(|| {
            self.listings
                .values()
                .filter(|c| !c.failed && !c.walked && !c.root.as_os_str().is_empty())
                .filter(|c| folder.starts_with(&c.root))
                .max_by_key(|c| c.listed_at)
        })
    }

    /// Whether a listing is running (the palette shows `Listing` for any folder not listed yet,
    /// so only the tests ask).
    #[cfg(test)]
    pub fn running(&self) -> bool {
        self.running
    }

    /// The screenshots' listing: `paths` under `root`, as if just listed.
    #[cfg(feature = "ui-shots")]
    pub fn set_for_shots(&mut self, folder: PathBuf, root: PathBuf, mut paths: Vec<String>) {
        // Sorted, as every listing is.
        paths.sort_unstable();
        self.listings.insert(
            folder,
            CachedFiles {
                root,
                paths: Arc::new(paths),
                more: 0,
                walked: false,
                failed: false,
                listed_at: Instant::now(),
                wait: FRESH,
            },
        );
    }
}

/// The best `limit` of `paths` for `query` (score desc, then shorter path, then by path) and how
/// many matched in all. None when `current` is no longer `generation` (a newer query started),
/// checked every `CANCEL_EVERY` paths. A blank query matches nothing.
pub fn rank_files(
    paths: &[String],
    query: &str,
    limit: usize,
    generation: u64,
    current: &AtomicU64,
) -> Option<(Vec<FileHit>, usize)> {
    if query.trim().is_empty() {
        return Some((Vec::new(), 0));
    }
    let mut matched: Vec<(i32, usize)> = Vec::new();
    for (i, path) in paths.iter().enumerate() {
        if i.is_multiple_of(CANCEL_EVERY) && current.load(Ordering::Relaxed) != generation {
            return None;
        }
        if let Some(m) = fuzzy_path(query, path) {
            matched.push((m.score, i));
        }
    }
    let total = matched.len();
    matched.sort_by(|(sa, a), (sb, b)| {
        sb.cmp(sa)
            .then_with(|| paths[*a].chars().count().cmp(&paths[*b].chars().count()))
            .then_with(|| paths[*a].cmp(&paths[*b]))
    });
    matched.truncate(limit);
    let hits = matched
        .into_iter()
        .filter_map(|(_, i)| {
            fuzzy_path(query, &paths[i]).map(|m| FileHit {
                rel: paths[i].clone(),
                positions: m.positions,
                score: m.score,
            })
        })
        .collect();
    Some((hits, total))
}

#[cfg(test)]
#[path = "palette_files_tests.rs"]
mod tests;
