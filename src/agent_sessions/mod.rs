//! Agent sessions fuxx started (M11az): each session an agent tab starts (Terminal Agentic or Native) is recorded, so
//! Settings → Agents can list them per agent and project with their size, resume one, and delete the ones you tick,
//! an agent's at once (Clean), or those unused for a while. A session a tab resumed without fuxx having started it is
//! "from your setup": listed, but only a tick deletes it. This file is the door. Must not: delete a session open in a
//! tab or held by another process, anything outside the agent's own folder, or another program's database.

mod model;
mod store;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use gpui::App;

use store::Record;

/// The record, loaded at start.
pub(crate) struct Sessions {
    record: Record,
    /// Where it is saved; none in unit tests.
    path: Option<PathBuf>,
}

impl gpui::Global for Sessions {}

/// This build's record: none in unit tests (they never touch yours), a scene's own in the screenshots.
fn path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    #[cfg(feature = "ui-shots")]
    return Some(crate::test_temp::dir("agent-sessions").join("agent-sessions.json"));
    #[cfg(not(feature = "ui-shots"))]
    crate::workspace::home_dir().map(|home| store::record_path(&home, cfg!(debug_assertions)))
}

/// Loads the record (dropping sessions whose agent folder is gone) as the global.
pub(crate) fn init(cx: &mut App) {
    let path = path();
    let mut record = path.as_deref().map(Record::load).unwrap_or_default();
    prune(&mut record);
    cx.set_global(Sessions { record, path });
}

/// Drops the sessions whose agent folder is gone (an account removed since): nothing of theirs is left to delete.
pub(crate) fn prune(record: &mut Record) {
    record.retain(|e| e.home.exists());
}
