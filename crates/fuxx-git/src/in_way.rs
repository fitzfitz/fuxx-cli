//! The files not committed that a switch would write over, and what each is. Read through `branch_list`; pure.
//!
//! Must not: run git, or know what is shown of them.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// What a file not committed is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    Modified,
    Staged,
    Deleted,
    New,
}

/// The files not committed that a switch to a branch would write over, by path.
pub type InWay = Vec<(PathBuf, FileState)>;

/// Uncommitted files that the target branch also changes.
pub fn in_way(dirty: &HashMap<PathBuf, FileState>, changed: &HashSet<PathBuf>) -> InWay {
    let hit = dirty.iter().filter(|(path, _)| changed.contains(*path));
    let mut all: InWay = hit.map(|(path, state)| (path.clone(), *state)).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}
