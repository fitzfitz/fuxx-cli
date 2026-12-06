//! The rules, without the disk: which folders are closed and which go, the folder names, the setting, and how a size
//! reads. A folder belongs to the process it was made for; while that process runs, nothing touches it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A folder with no owner yet is a tab starting: kept this long.
pub(super) const GRACE: Duration = Duration::from_secs(10 * 60);

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Digits in a folder name's time (Unix milliseconds: 13 until the year 2286).
const MILLIS_DIGITS: usize = 13;

/// How long closed tabs' folders stay before they go on their own (`temp-files-keep`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Keep {
    Off,
    Day1,
    #[default]
    Day7,
    Day30,
}

impl Keep {
    /// In Settings' order.
    pub(crate) const ALL: [Keep; 4] = [Keep::Off, Keep::Day1, Keep::Day7, Keep::Day30];

    /// As written in the settings file.
    pub(crate) fn value(self) -> &'static str {
        match self {
            Keep::Off => "off",
            Keep::Day1 => "1d",
            Keep::Day7 => "7d",
            Keep::Day30 => "30d",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Keep::Off => "Off",
            Keep::Day1 => "1 day",
            Keep::Day7 => "7 days",
            Keep::Day30 => "30 days",
        }
    }

    /// How long a closed folder stays; `None`: until you press Clean.
    pub(crate) fn age(self) -> Option<Duration> {
        match self {
            Keep::Off => None,
            Keep::Day1 => Some(DAY),
            Keep::Day7 => Some(DAY * 7),
            Keep::Day30 => Some(DAY * 30),
        }
    }
}

/// One tab's folder as read from the disk.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Folder {
    pub path: PathBuf,
    /// The process it was made for (`.fuxx-owner`); none while its tab starts, or if writing it failed.
    pub owner: Option<u32>,
    pub made: SystemTime,
    /// When a sweep first saw its owner gone (`.fuxx-closed`).
    pub closed: Option<SystemTime>,
}

/// Why folders are going: Clean (every closed one) or a sweep (closed longer than the setting).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    Clean,
    Sweep(Keep),
}

/// Whether `folder` is still its tab's: its owner runs, or it has none yet and is young.
fn in_use(folder: &Folder, alive: &HashSet<u32>, now: SystemTime) -> bool {
    match folder.owner {
        Some(pid) => alive.contains(&pid),
        None => now.duration_since(folder.made).unwrap_or_default() < GRACE,
    }
}

/// The folders whose owner is gone and that aren't stamped closed yet. Without a process list (`alive: None`), none.
pub(crate) fn newly_closed<'a>(
    folders: &'a [Folder],
    alive: Option<&HashSet<u32>>,
    now: SystemTime,
) -> Vec<&'a Path> {
    let Some(alive) = alive else {
        return Vec::new();
    };
    folders
        .iter()
        .filter(|f| f.closed.is_none() && !in_use(f, alive, now))
        .map(|f| f.path.as_path())
        .collect()
}

/// The folders that go: never one in use; Clean takes every other, a sweep those closed longer than its setting.
/// Without a process list (`alive: None`), none.
pub(crate) fn to_delete<'a>(
    folders: &'a [Folder],
    alive: Option<&HashSet<u32>>,
    now: SystemTime,
    why: Why,
) -> Vec<&'a Path> {
    let Some(alive) = alive else {
        return Vec::new();
    };
    folders
        .iter()
        .filter(|f| !in_use(f, alive, now))
        .filter(|f| match why {
            Why::Clean => true,
            Why::Sweep(keep) => keep.age().is_some_and(|age| {
                f.closed
                    .and_then(|closed| now.duration_since(closed).ok())
                    .is_some_and(|ago| ago > age)
            }),
        })
        .map(|f| f.path.as_path())
        .collect()
}

/// A tab's folder name: `<kind>-<Unix millis>-<n>`.
pub(crate) fn dir_name(kind: &str, now: SystemTime, n: u64) -> String {
    let millis = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!("{kind}-{millis:0width$}-{n}", width = MILLIS_DIGITS)
}

/// `name` as a folder kind: lowercase letters, digits and `-` only; `agent` when nothing is left.
pub(crate) fn kind_of(name: &str) -> String {
    let kind: String = name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    let kind = kind.trim_matches('-');
    if kind.is_empty() {
        "agent".to_string()
    } else {
        kind.to_string()
    }
}

/// Whether `name` is a folder fuxx made (`dir_name`'s shape): only these are ever deleted.
pub(crate) fn is_ours(name: &str) -> bool {
    let mut parts = name.rsplitn(3, '-');
    let (Some(n), Some(millis), Some(kind)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    digits(n)
        && digits(millis)
        && millis.len() == MILLIS_DIGITS
        && !kind.is_empty()
        && kind_of(kind) == kind
}

/// A size for Settings: 1000-based, a decimal from MB up.
pub(crate) fn size_label(bytes: u64) -> String {
    const KB: u64 = 1_000;
    const MB: u64 = 1_000_000;
    const GB: u64 = 1_000_000_000;
    match bytes {
        b if b < KB => format!("{b} B"),
        b if b < MB => format!("{} KB", b / KB),
        b if b < GB => format!("{:.1} MB", b as f64 / MB as f64),
        b => format!("{:.1} GB", b as f64 / GB as f64),
    }
}
