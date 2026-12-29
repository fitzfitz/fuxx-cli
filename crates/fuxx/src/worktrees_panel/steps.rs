//! Where an agent's own steps say it worked, turn by turn: what puts its tab in a worktree its process never moved to
//! (chore, 2026-12-29). Pure.
//!
//! Must not: know of worktrees (`place` matches the places to them), or touch the disk.

use std::path::Path;
use std::path::PathBuf;

use fuxx_agent::agent_activity::{Activity, of};
use fuxx_agent::agent_conversation::Item;

use crate::agent_steps::file_key;

/// Turns of work looked back over.
const TURNS: usize = 20;

/// A folder a step worked in, or a file it changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub path: PathBuf,
    /// The step named it in full. Else it was read against the tab's folder, and the agent's shell may have stood
    /// elsewhere.
    pub sure: bool,
}

/// What one turn worked in: never empty.
pub(crate) type Turn = Vec<Place>;

/// The turns of `items` that changed a file or ran a command somewhere, subagents' included, the latest first. `live_from`:
/// where the chat read back ends; `cwd`: the tab's folder.
pub(crate) fn turns(
    items: &[Item],
    live_from: usize,
    cwd: &Path,
    home: Option<&Path>,
) -> Vec<Turn> {
    let mut found: Vec<Turn> = Vec::new();
    let mut turn = Turn::new();
    for (ix, item) in items.iter().enumerate().rev() {
        if matches!(item, Item::You { to: None, .. }) {
            if !turn.is_empty() && ended(&items[..ix], live_from) {
                turn.reverse();
                found.push(std::mem::take(&mut turn));
            }
            if found.len() == TURNS {
                return found;
            }
            continue;
        }
        let Some(activity) = of(item).filter(|a| !a.not_run) else {
            continue;
        };
        for place in places(&activity, cwd, home).into_iter().rev() {
            if !turn.contains(&place) {
                turn.push(place);
            }
        }
    }
    if !turn.is_empty() {
        turn.reverse();
        found.push(turn);
    }
    found
}

/// Whether Main's turn was over after `before`, so that your message there starts another: said mid-turn, it doesn't.
/// A chat read back doesn't say which words ended one: any may have.
fn ended(before: &[Item], live_from: usize) -> bool {
    let last = before.iter().enumerate().rev().find_map(|(ix, item)| {
        Some(match item {
            Item::Agent {
                parent: None,
                ends_turn,
                ..
            } => *ends_turn || ix < live_from,
            // Stopped.
            Item::Tool {
                parent: None,
                running,
                ok,
                ..
            } => !running && ok.is_none(),
            Item::Error(_) => true,
            _ => return None,
        })
    });
    last.unwrap_or(true)
}

/// Where one step worked.
fn places(activity: &Activity, cwd: &Path, home: Option<&Path>) -> Vec<Place> {
    let own = activity.ran_in.as_deref();
    let own = own.map(|dir| read(dir, cwd, home));
    // Known, so what is read against it is too.
    let own = own.filter(|own| own.path != file_key("", cwd));
    let against = |path: &str| match &own {
        Some(own) => Place {
            sure: own.sure,
            ..read(path, &own.path, home)
        },
        None => read(path, cwd, home),
    };
    // Only the shell knows a variable.
    let folders = activity.places.iter().filter(|p| !p.contains(['$', '`']));
    let files = activity.changed().map(|t| &t.path);
    let files = files.filter(|p| !p.starts_with(['$', '`']));
    let named: Vec<Place> = folders.chain(files).map(|p| against(p)).collect();
    own.iter().cloned().chain(named).collect()
}

fn read(path: &str, dir: &Path, home: Option<&Path>) -> Place {
    let below = path
        .strip_prefix('~')
        .filter(|p| p.is_empty() || p.starts_with('/'));
    let path = match below.zip(home) {
        Some((rest, home)) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(path),
    };
    Place {
        path: file_key(&path.to_string_lossy(), dir),
        sure: path.is_absolute(),
    }
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;
