//! The worktrees being made, for every window and every list of them.
//!
//! Must not: run git, or draw.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use fuxx_git::worktrees::Listed;
use gpui::{App, Global};

use super::look::real_path;

/// Worktrees being made, whichever window makes them: no row, never deleted. git lists one while it still fills it. Twice
/// where two windows were asked for the same one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Making(Vec<PathBuf>);

impl Global for Making {}

impl Making {
    /// Those of now.
    pub(crate) fn now(cx: &App) -> Making {
        cx.try_global::<Making>().cloned().unwrap_or_default()
    }

    pub(crate) fn begin(at: PathBuf, cx: &mut App) {
        cx.default_global::<Making>().0.push(at);
    }

    pub(crate) fn end(at: &Path, cx: &mut App) {
        let all = &mut cx.default_global::<Making>().0;
        if let Some(i) = all.iter().position(|p| p == at) {
            all.swap_remove(i);
        }
    }

    /// Those of `folders` that are being made.
    pub(crate) fn among(&self, folders: &[PathBuf]) -> HashSet<PathBuf> {
        let made: HashSet<PathBuf> = self.0.iter().map(|at| real_path(at)).collect();
        let theirs = folders.iter().filter(|at| made.contains(&real_path(at)));
        theirs.cloned().collect()
    }

    /// `listed` without them, `real` being a path as the disk has it. The main folder always stays.
    pub(crate) fn leave_out(
        &self,
        mut listed: Vec<Listed>,
        real: &dyn Fn(&Path) -> PathBuf,
    ) -> Vec<Listed> {
        let made: HashSet<PathBuf> = self.0.iter().map(|at| real(at)).collect();
        listed.retain(|l| l.main || made.is_empty() || !made.contains(&real(&l.path)));
        listed
    }
}

#[cfg(test)]
#[path = "making_tests.rs"]
mod tests;
