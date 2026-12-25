//! The measure (M11be): every place's space on disk, fuxx's first, then the agents', then the
//! projects', each sent as it's done. Blocks: run it on the background executor.

use std::path::Path;

use fuxx_base::disk::{Part, disk_usage, parts};
use fuxx_git::worktrees::has_changes;

use super::rows::CLAUDE_SESSIONS;
use super::state::{Measured, PlaceKey, Places};

/// How many of an agent folder's entries are listed before "Everything else".
pub(crate) const AGENT_PARTS: usize = 6;

/// Measures `places`, sending each result; `git` tells a worktree's changes (none: unknown).
pub(crate) fn measure(places: &Places, git: Option<&Path>, mut send: impl FnMut(Measured)) {
    for (place, paths) in &places.fuxx {
        let parts = largest_first(paths.iter().map(|p| part(p, None)).collect());
        send(sum(PlaceKey::Fuxx(*place), parts, Vec::new()));
    }
    for (ix, agent) in places.agents.iter().enumerate() {
        let key = PlaceKey::Agent(ix);
        match agent.places.as_slice() {
            [(_, path)] => send(Measured {
                key,
                bytes: disk_usage(path),
                parts: parts(path, AGENT_PARTS),
                changes: Vec::new(),
            }),
            many => {
                let parts = many.iter().map(|(label, p)| part(p, Some(label))).collect();
                send(sum(key, largest_first(parts), Vec::new()));
            }
        }
    }
    for (ix, project) in places.projects.iter().enumerate() {
        let mut parts = Vec::new();
        if !project.claude.is_empty() {
            parts.push(Part {
                name: CLAUDE_SESSIONS.to_string(),
                path: project.claude.first().cloned(),
                bytes: project.claude.iter().map(|p| disk_usage(p)).sum(),
            });
        }
        let mut changes = Vec::new();
        for wt in &project.worktrees {
            let name = wt.branch.clone().unwrap_or_else(|| file_name(&wt.path));
            parts.push(part(&wt.path, Some(&format!("Worktree {name}"))));
            changes.push(git.and_then(|git| has_changes(git, &wt.path)));
        }
        send(sum(PlaceKey::Project(ix), parts, changes));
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
