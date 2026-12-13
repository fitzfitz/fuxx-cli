//! Deleting a recorded session the way its agent needs (its files, its own command, or Codex's `thread/delete`), and
//! its size. Blocking: off the UI thread.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::model::Entry;
use super::store::remove_files;
use fuxx_agent::providers::{DeleteWay, Probe, by_name};

/// How long an agent's own delete may take.
const LIMIT: Duration = Duration::from_secs(20);

/// Session `entry`'s files and folders (its agent's answer; none for an agent fuxx no longer knows).
pub(crate) fn files(entry: &Entry) -> Vec<PathBuf> {
    by_name(&entry.agent)
        .map(|p| p.session_files(&entry.home, &entry.project, &entry.id))
        .unwrap_or_default()
}

/// Its bytes on disk; `None` when they can't be known (opencode: in its database).
pub(crate) fn size(entry: &Entry) -> Option<u64> {
    let provider = by_name(&entry.agent)?;
    if matches!(provider.delete_way(&entry.id), DeleteWay::Run(_)) {
        return None;
    }
    Some(
        files(entry)
            .iter()
            .map(|f| crate::temp_files::size_of(f))
            .sum(),
    )
}

/// Deletes session `entry` its agent's way, with the tab's account env: the bytes freed (as far as known).
pub(crate) fn delete(entry: &Entry) -> Result<u64, String> {
    let provider =
        by_name(&entry.agent).ok_or_else(|| format!("fuxx doesn't know {}", entry.agent))?;
    let files = provider.session_files(&entry.home, &entry.project, &entry.id);
    let way = provider.delete_way(&entry.id);
    run_way(way, &entry.id, &entry.home, &files, &entry.env)
}

/// Runs `way` for session `id` (its `files` under `home`); a way that fails deletes nothing more.
pub(crate) fn run_way(
    way: DeleteWay,
    id: &str,
    home: &Path,
    files: &[PathBuf],
    env: &[(String, String)],
) -> Result<u64, String> {
    let probe = |argv: Vec<String>, stdin: Vec<String>, until: Option<fn(&str) -> bool>| Probe {
        argv,
        stdin,
        until,
        env: env.to_vec(),
    };
    match way {
        DeleteWay::None => Err("its agent can't delete it".into()),
        DeleteWay::Files => remove_files(home, files),
        DeleteWay::Run(argv) => run(&probe(argv, Vec::new(), None), home).map(|_| 0),
        DeleteWay::CodexThread => {
            let size: u64 = files.iter().map(|f| crate::temp_files::size_of(f)).sum();
            let lines = fuxx_codex::delete_thread_lines(id, env!("CARGO_PKG_VERSION"));
            let until: fn(&str) -> bool = |line| fuxx_codex::delete_thread_reply(line).is_some();
            let said = run(&probe(fuxx_codex::command(), lines, Some(until)), home)?;
            said.lines()
                .find_map(fuxx_codex::delete_thread_reply)
                .unwrap_or_else(|| Err("Codex didn't answer".into()))?;
            // What Codex left (a copy it doesn't track) goes too: named by the id, inside its folder.
            remove_files(home, files)?;
            Ok(size)
        }
    }
}

/// Runs `probe` in `home` (or `/` if it's gone) with the login `PATH`, within `LIMIT`.
fn run(probe: &Probe, home: &Path) -> Result<String, String> {
    let cwd = if home.is_dir() { home } else { Path::new("/") };
    let path = crate::agent_catalog::login_path();
    crate::agent_catalog::run_probe(probe, cwd, path.as_deref(), LIMIT)
}
