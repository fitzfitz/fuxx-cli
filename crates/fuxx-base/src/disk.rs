//! Space on disk (M11be): how much a file or folder takes, as `du` and Finder's "on disk" count
//! it (allocated blocks), walking without following links and skipping what can't be read. Blocks:
//! call it off the UI thread.

use std::path::{Path, PathBuf};

/// The last part's name when `parts` sums the rest.
pub const EVERYTHING_ELSE: &str = "Everything else";

/// One of a folder's entries and its size (`path`: none for "Everything else").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub path: Option<PathBuf>,
    pub bytes: u64,
}

/// The space `path` takes on disk; 0 when it isn't there. A link counts as itself.
pub fn disk_usage(path: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    let own = meta.blocks().saturating_mul(512);
    if !meta.is_dir() {
        return own;
    }
    let inside = std::fs::read_dir(path)
        .map(|entries| entries.flatten().map(|e| disk_usage(&e.path())).sum())
        .unwrap_or(0u64);
    own.saturating_add(inside)
}

/// `folder`'s size and its parts (as `parts`) from one walk.
pub fn usage_and_parts(folder: &Path, n: usize) -> (u64, Vec<Part>) {
    use std::os::unix::fs::MetadataExt;
    let own = std::fs::symlink_metadata(folder).map_or(0, |m| m.blocks().saturating_mul(512));
    let parts = parts(folder, n);
    let inside: u64 = parts.iter().map(|p| p.bytes).sum();
    (own.saturating_add(inside), parts)
}

/// `folder`'s entries, largest first (then by name): the `n` largest, then the rest summed as
/// one part ("Everything else"), when there is a rest.
pub fn parts(folder: &Path, n: usize) -> Vec<Part> {
    let mut all: Vec<Part> = std::fs::read_dir(folder)
        .into_iter()
        .flat_map(|entries| entries.flatten())
        .map(|e| {
            let path = e.path();
            Part {
                name: e.file_name().to_string_lossy().into_owned(),
                bytes: disk_usage(&path),
                path: Some(path),
            }
        })
        .collect();
    all.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    if all.len() > n {
        let rest: u64 = all.drain(n..).map(|p| p.bytes).sum();
        all.push(Part {
            name: EVERYTHING_ELSE.to_string(),
            path: None,
            bytes: rest,
        });
    }
    all
}

#[cfg(test)]
#[path = "disk_tests.rs"]
mod tests;
