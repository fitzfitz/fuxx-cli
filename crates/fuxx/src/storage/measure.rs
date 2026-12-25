//! The measure (M11be): every place's space on disk, fuxx's first, then the agents', then the
//! projects', each sent as it's done. Blocks: run it on the background executor.

use std::path::{Path, PathBuf};

use fuxx_base::disk::{Part, disk_usage, usage_and_parts};
use fuxx_git::worktrees::{has_changes, main_worktree, worktrees};

use super::places::{agent_places, fuxx_places, projects};
use super::rows::{CLAUDE_SESSIONS, CLAUDE_SESSIONS_SHARED};
use super::state::{Measured, PlaceKey, Places};

/// What the page reads on the UI thread before measuring: your home folder, whether this is a
/// debug build, the agents' added accounts (agent, label, folder), the folders open workspaces
/// have, and every Claude folder (yours and each account's).
#[derive(Clone, Debug, Default)]
pub(crate) struct Inputs {
    pub home: PathBuf,
    pub dev: bool,
    pub accounts: Vec<(String, String, PathBuf)>,
    pub known: Vec<PathBuf>,
    pub claude_homes: Vec<PathBuf>,
}

/// The places to measure (checks the folders and runs git for the projects: off the UI thread).
/// A project is its repository's main worktree, so a folder inside an agent's worktree joins the
/// project it was made from.
pub(crate) fn places_of(inputs: &Inputs, git: Option<&Path>) -> Places {
    let top_of = |dir: &Path| main_worktree(git?, dir);
    let worktrees_of = |root: &Path| git.and_then(|git| worktrees(git, root)).unwrap_or_default();
    let known: Vec<PathBuf> = inputs
        .known
        .iter()
        .filter(|f| f.is_dir())
        .cloned()
        .collect();
    Places {
        fuxx: fuxx_places(&inputs.home, inputs.dev),
        agents: agent_places(&inputs.home, &inputs.accounts),
        projects: projects(&known, top_of, worktrees_of, &inputs.claude_homes),
    }
}

/// How many of an agent folder's entries are listed before "Everything else".
pub(crate) const AGENT_PARTS: usize = 6;

/// Measures `places`, sending each result; `git` tells a worktree's changes (none: unknown).
/// `send` answers whether anyone still listens: once not (Settings closed), the walk stops.
pub(crate) fn measure(places: &Places, git: Option<&Path>, mut send: impl FnMut(Measured) -> bool) {
    for (place, paths) in &places.fuxx {
        let parts = largest_first(paths.iter().map(|p| part(p, None)).collect());
        if !send(sum(PlaceKey::Fuxx(*place), parts, Vec::new())) {
            return;
        }
    }
    for (ix, agent) in places.agents.iter().enumerate() {
        let key = PlaceKey::Agent(ix);
        let measured = match agent.places.as_slice() {
            [(_, path)] => {
                let (bytes, parts) = usage_and_parts(path, AGENT_PARTS);
                Measured {
                    key,
                    bytes,
                    parts,
                    changes: Vec::new(),
                }
            }
            many => {
                let parts = many.iter().map(|(label, p)| part(p, Some(label))).collect();
                sum(key, largest_first(parts), Vec::new())
            }
        };
        if !send(measured) {
            return;
        }
    }
    for (ix, project) in places.projects.iter().enumerate() {
        let mut parts = Vec::new();
        if !project.claude.is_empty() {
            let sizes: Vec<(u64, &PathBuf)> =
                project.claude.iter().map(|p| (disk_usage(p), p)).collect();
            let largest = sizes.iter().max_by_key(|(bytes, _)| *bytes);
            let name = if project.claude_shared {
                CLAUDE_SESSIONS_SHARED
            } else {
                CLAUDE_SESSIONS
            };
            parts.push(Part {
                name: name.to_string(),
                path: largest.map(|(_, p)| (*p).clone()),
                bytes: sizes.iter().map(|(bytes, _)| bytes).sum(),
            });
        }
        let mut changes = Vec::new();
        for wt in &project.worktrees {
            let name = wt.branch.clone().unwrap_or_else(|| file_name(&wt.path));
            parts.push(part(&wt.path, Some(&format!("Worktree {name}"))));
            changes.push(git.and_then(|git| has_changes(git, &wt.path)));
        }
        if !send(sum(PlaceKey::Project(ix), parts, changes)) {
            return;
        }
    }
}

/// `path` as a part, named `name` or its file name.
fn part(path: &Path, name: Option<&str>) -> Part {
    Part {
        name: name.map_or_else(|| file_name(path), str::to_string),
        path: Some(path.to_path_buf()),
        bytes: disk_usage(path),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy())
        .into_owned()
}

fn largest_first(mut parts: Vec<Part>) -> Vec<Part> {
    parts.sort_by_key(|p| std::cmp::Reverse(p.bytes));
    parts
}

fn sum(key: PlaceKey, parts: Vec<Part>, changes: Vec<Option<bool>>) -> Measured {
    Measured {
        key,
        bytes: parts.iter().map(|p| p.bytes).sum(),
        parts,
        changes,
    }
}

#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
