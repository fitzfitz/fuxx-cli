//! The Storage page's rows (M11be, pure): fuxx's places, the agents and the projects as the
//! page draws them, from the state.

use std::path::PathBuf;

use super::places::FuxxPlace;
use super::state::{PlaceKey, StorageState};

/// A project's Claude sessions part's name (shared: another open folder's path gives Claude the
/// same folder name, so they're counted once, here).
pub(crate) const CLAUDE_SESSIONS: &str = "Claude sessions";
pub(crate) const CLAUDE_SESSIONS_SHARED: &str = "Claude sessions (shared with another folder)";

/// A place's Clean: none, ready, off (an update is downloading), what it freed, or it failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Clean {
    None,
    Ready,
    Off,
    Freed(u64),
    Failed,
}

/// One row of the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Row {
    /// A group's title and its total (none until all of it is measured).
    Group {
        title: &'static str,
        bytes: Option<u64>,
    },
    /// A place or one of its parts (`depth` 2), its size (none: "Measuring…"), whether it opens.
    Place {
        key: PlaceKey,
        label: String,
        path: Option<PathBuf>,
        bytes: Option<u64>,
        depth: u8,
        open: Option<bool>,
        clean: Clean,
        changes: bool,
    },
    /// "Sessions fuxx started: N · size  Manage →" for `agent`.
    Sessions {
        agent: String,
        count: usize,
        bytes: u64,
    },
    /// "Nothing kept here."
    Nothing,
}

/// The page's top line once measured, from how long ago.
pub(crate) fn measured_words(ago: std::time::Duration) -> String {
    match ago.as_secs() / 60 {
        0 => "Measured just now".to_string(),
        min @ 1..=59 => format!("Measured {min} min ago"),
        min => format!("Measured {} h ago", min / 60),
    }
}

/// The rows for `state`; `sessions`: (agent, count, bytes) of the sessions fuxx started;
/// `downloading`: an update is downloading (the updates' Clean is off).
pub(crate) fn storage_rows(
    state: &StorageState,
    sessions: &[(String, usize, u64)],
    downloading: bool,
) -> Vec<Row> {
    let Some(places) = &state.places else {
        return Vec::new();
    };
    let bytes = |key: PlaceKey| state.sizes.get(&key).map(|m| m.bytes);
    let total = |keys: &[PlaceKey]| keys.iter().map(|&k| bytes(k)).sum::<Option<u64>>();
    let mut rows = Vec::new();

    let fuxx: Vec<PlaceKey> = places
        .fuxx
        .iter()
        .map(|(p, _)| PlaceKey::Fuxx(*p))
        .collect();
    rows.push(Row::Group {
        title: "fuxx",
        bytes: total(&fuxx),
    });
    for (place, _) in &places.fuxx {
        // Temp files' Clean is the group's above; its row here gives its size and Show.
        let key = PlaceKey::Fuxx(*place);
        let size = bytes(key);
        let clean = match place {
            FuxxPlace::Updates if downloading => Clean::Off,
            FuxxPlace::Updates if state.clean_problem.is_some() => Clean::Failed,
            FuxxPlace::Updates => match state.freed {
                Some(freed) => Clean::Freed(freed),
                None if size.unwrap_or(0) > 0 => Clean::Ready,
                None => Clean::None,
            },
            _ => Clean::None,
        };
        rows.push(place_row(
            key,
            place.label().into(),
            largest(state, key),
            size,
            1,
            None,
            clean,
        ));
    }

    let agents: Vec<PlaceKey> = (0..places.agents.len()).map(PlaceKey::Agent).collect();
    rows.push(Row::Group {
        title: "Agents",
        bytes: total(&agents),
    });
    for key in by_size(state, agents) {
        let PlaceKey::Agent(ix) = key else { continue };
        let agent = &places.agents[ix];
        let label = match agent.places.as_slice() {
            [(place, _)] => format!("{} \u{b7} {place}", agent.name),
            _ => agent.name.clone(),
        };
        let open = state.is_open(key);
        let path = agent.places.first().map(|(_, p)| p.clone());
        rows.push(place_row(
            key,
            label,
            path,
            bytes(key),
            1,
            Some(open),
            Clean::None,
        ));
        if open {
            parts_rows(state, key, &mut rows);
            let mine = sessions
                .iter()
                .find(|(a, _, _)| agent.agents.contains(&a.as_str()));
            if let Some((agent, count, bytes)) = mine {
                rows.push(Row::Sessions {
                    agent: agent.clone(),
                    count: *count,
                    bytes: *bytes,
                });
            }
        }
    }

    let projects: Vec<PlaceKey> = (0..places.projects.len()).map(PlaceKey::Project).collect();
    rows.push(Row::Group {
        title: "Projects",
        bytes: total(&projects),
    });
    for key in by_size(state, projects) {
        let PlaceKey::Project(ix) = key else { continue };
        let root = &places.projects[ix].root;
        let name = root.file_name().map_or_else(
            || root.to_string_lossy().into_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let open = state.is_open(key);
        rows.push(place_row(
            key,
            name,
            Some(root.clone()),
            bytes(key),
            1,
            Some(open),
            Clean::None,
        ));
        if open {
            let before = rows.len();
            parts_rows(state, key, &mut rows);
            if rows.len() == before && state.sizes.contains_key(&key) {
                rows.push(Row::Nothing);
            }
        }
    }
    rows
}

/// A place's row.
fn place_row(
    key: PlaceKey,
    label: String,
    path: Option<PathBuf>,
    bytes: Option<u64>,
    depth: u8,
    open: Option<bool>,
    clean: Clean,
) -> Row {
    Row::Place {
        key,
        label,
        path,
        bytes,
        depth,
        open,
        clean,
        changes: false,
    }
}

/// The measured parts of `key`, as rows under it (a project's worktrees with their changes).
fn parts_rows(state: &StorageState, key: PlaceKey, rows: &mut Vec<Row>) {
    let Some(m) = state.sizes.get(&key) else {
        return;
    };
    // A project's parts: its Claude sessions first (when it has some), then each worktree.
    let worktrees_from = m.parts.len() - m.changes.len();
    for (i, part) in m.parts.iter().enumerate() {
        let changes = i
            .checked_sub(worktrees_from)
            .and_then(|w| m.changes.get(w).copied().flatten())
            .unwrap_or(false);
        rows.push(Row::Place {
            key,
            label: part.name.clone(),
            path: part.path.clone(),
            bytes: Some(part.bytes),
            depth: 2,
            open: None,
            clean: Clean::None,
            changes,
        });
    }
}

/// The largest part's path (what Show opens for a place made of several folders).
fn largest(state: &StorageState, key: PlaceKey) -> Option<PathBuf> {
    let m = state.sizes.get(&key)?;
    m.parts.iter().find_map(|p| p.path.clone())
}

/// `keys` largest first once measured (unmeasured ones keep their order, after none).
fn by_size(state: &StorageState, mut keys: Vec<PlaceKey>) -> Vec<PlaceKey> {
    keys.sort_by_key(|k| std::cmp::Reverse(state.sizes.get(k).map_or(0, |m| m.bytes)));
    keys
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
