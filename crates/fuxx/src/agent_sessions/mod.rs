//! Agent sessions fuxx started (M11az): each session an agent tab starts (Terminal Agentic or Native) is recorded, so
//! Settings → Agents can list them per agent and project with their size, resume one, and delete the ones you tick,
//! an agent's at once (Clean), or those unused for a while. A session a tab resumed without fuxx having started it is
//! "from your setup": listed, but only a tick deletes it. This file is the door. Must not: delete a session open in a
//! tab or held by another process, anything outside the agent's own folder, or another program's database.

pub(crate) mod delete;
mod model;
mod scope;
mod side;
mod side_pick;
mod side_words;
mod store;
#[cfg(test)]
mod tests;
mod tidy;
mod views;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use gpui::App;

use fuxx_agent::providers::Provider;
use model::Entry;
pub(crate) use model::{Keep, Why};
pub(crate) use scope::Scope;
#[cfg(feature = "ui-shots")]
pub(crate) use side::menu_case;
pub(crate) use side::{Side, header_count};
use store::Record;
#[cfg(test)]
use views::EMPTY;
pub(crate) use views::{SessionsGroup, keep_switch};

/// The record, loaded at start.
pub(crate) struct Sessions {
    record: Record,
    /// Where it is saved; none in unit tests.
    path: Option<PathBuf>,
    /// Bumped by each change, so an older save finishing late never overwrites a newer one.
    generation: u64,
}

impl gpui::Global for Sessions {}

/// This build's record: none in unit tests (they never touch yours), a scene's own in the screenshots.
fn path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    #[cfg(feature = "ui-shots")]
    return Some(fuxx_base::test_temp::dir("agent-sessions").join("agent-sessions.json"));
    #[cfg(not(feature = "ui-shots"))]
    fuxx_base::paths::home().map(|home| store::record_path(&home, cfg!(debug_assertions)))
}

/// Loads the record (dropping sessions whose agent folder is gone) as the global.
pub(crate) fn init(cx: &mut App) {
    let path = path();
    let mut record = path.as_deref().map(Record::load).unwrap_or_default();
    prune(&mut record);
    cx.set_global(Sessions {
        record,
        path,
        generation: 0,
    });
}

/// Drops the sessions whose agent folder is gone (an account removed since): nothing of theirs is left to delete.
pub(crate) fn prune(record: &mut Record) {
    record.retain(|e| e.home.exists());
}

/// Unix seconds now.
pub(crate) fn now() -> u64 {
    fuxx_base::clock::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A tab began (or resumed) a session.
pub(crate) struct Began<'a> {
    /// The provider's name.
    pub agent: &'a str,
    /// The agent's own folder for the tab's account (`Provider::session_home`).
    pub home: PathBuf,
    /// The tab's account env.
    pub env: &'a [(String, String)],
    pub id: &'a str,
    /// The tab's folder.
    pub project: &'a Path,
    /// The id the tab asked to resume in this run, if any.
    pub resumed: Option<&'a str>,
    pub title: Option<&'a str>,
    /// The session the tab showed until this one (a `/new`, a fork…).
    pub previous: Option<&'a str>,
}

/// Records `began` in `record`: a session the tab resumed that fuxx didn't start is from your setup; any other new
/// id (a new tab, `/new`, a fork, a rewind) is fuxx's.
pub(crate) fn record_started(record: &mut Record, began: Began, now: u64) {
    let known = record.entries().iter().any(|e| e.id == began.id);
    let from_setup = began.resumed == Some(began.id) && !known;
    // The tab moved on (`/new`, a fork…): it used the old one until now.
    if let Some(previous) = began.previous.filter(|p| *p != began.id) {
        record.seen(previous, now);
    }
    record.started(Entry {
        agent: began.agent.to_string(),
        home: began.home,
        env: began.env.to_vec(),
        id: began.id.to_string(),
        project: began.project.to_path_buf(),
        title: began.title.map(str::to_string),
        started: now,
        seen: now,
        from_setup,
    });
}

/// An agent tab of `provider` (with its account `env`, in `project`) reported session `id`; `resumed`: the id it asked
/// to resume in this run; `previous`: the one it showed until now. Agents whose sessions fuxx doesn't keep (agy, added
/// ones) aren't recorded.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tab_started(
    provider: Option<&'static dyn Provider>,
    env: &[(String, String)],
    project: &Path,
    id: &str,
    resumed: Option<&str>,
    previous: Option<&str>,
    title: Option<&str>,
    cx: &mut App,
) {
    let (Some(provider), Some(home)) = (provider, fuxx_base::paths::home()) else {
        return;
    };
    let Some(home) = provider.session_home(env, &home) else {
        return;
    };
    let began = Began {
        agent: provider.info().name,
        home,
        env,
        id,
        project,
        resumed,
        title,
        previous,
    };
    change(cx, |record| record_started(record, began, now()));
}

/// Whether fuxx records `agent`'s sessions (it has a folder for them): Claude, Codex, Gemini, opencode; not agy or
/// added agents. Only the folder's shape is asked, so any home will do.
pub(crate) fn records_sessions(agent: &str) -> bool {
    fuxx_agent::providers::by_name(agent)
        .and_then(|p| p.session_home(&[], Path::new("/")))
        .is_some()
}

/// The sessions a confirmed delete is taking now, across every list (Settings' and the right sidebar's): a Resume of
/// one waits, wherever it is pressed (`Workspace::resume_session`).
#[derive(Default)]
struct Deleting(HashSet<String>);

impl gpui::Global for Deleting {}

/// The sessions being deleted now.
pub(crate) fn deleting(cx: &App) -> HashSet<String> {
    cx.try_global::<Deleting>()
        .map(|d| d.0.clone())
        .unwrap_or_default()
}

/// Whether session `id` is being deleted now.
pub(crate) fn is_deleting(id: &str, cx: &App) -> bool {
    cx.try_global::<Deleting>()
        .is_some_and(|d| d.0.contains(id))
}

/// `ids` start (`on`) or stop being deleted.
fn mark_deleting(ids: &[String], on: bool, cx: &mut App) {
    let set = &mut cx.default_global::<Deleting>().0;
    for id in ids {
        if on {
            set.insert(id.clone());
        } else {
            set.remove(id);
        }
    }
}

/// The tab showing session `id` closed: it was last used now.
pub(crate) fn on_closed(id: &str, cx: &mut App) {
    change(cx, |record| record.seen(id, now()));
}

/// Session `id`'s tab got its title.
pub(crate) fn on_titled(id: &str, title: &str, cx: &mut App) {
    change(cx, |record| record.retitle(id, title));
}

/// Changes the record (when loaded) and saves it off the UI thread.
fn change(cx: &mut App, edit: impl FnOnce(&mut Record)) {
    let Some(sessions) = cx.try_global::<Sessions>() else {
        return;
    };
    let before = sessions.record.clone();
    let sessions = cx.global_mut::<Sessions>();
    edit(&mut sessions.record);
    if sessions.record == before {
        return;
    }
    sessions.generation += 1;
    let (Some(path), record, generation) = (
        sessions.path.clone(),
        sessions.record.clone(),
        sessions.generation,
    ) else {
        return;
    };
    cx.background_executor()
        .spawn(async move { save(&record, &path, generation) })
        .detach();
}

/// The newest generation written.
static WRITTEN: Mutex<u64> = Mutex::new(0);

/// Writes `record` unless a newer change was written already.
fn save(record: &Record, path: &Path, generation: u64) {
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    if generation <= *written {
        return;
    }
    if let Err(e) = record.save(path) {
        eprintln!("[fuxx] agent sessions: {}: {e}", path.display());
    }
    *written = generation;
}

/// Agent tab session `live` (its view's) else `saved` (its tab's, not started yet): the one it shows.
pub(crate) fn session_of(live: Option<String>, saved: Option<&String>) -> Option<String> {
    live.or_else(|| saved.cloned())
}

/// The sessions open in a tab of any fuxx window.
pub(crate) fn open_ids(cx: &App) -> HashSet<String> {
    let open = cx
        .windows()
        .into_iter()
        .filter_map(|w| w.downcast::<crate::workspace::Workspace>())
        .filter_map(|w| w.read(cx).ok().map(|ws| ws.open_session_ids(cx)))
        .flatten();
    #[cfg(feature = "ui-shots")]
    let open = open.chain(
        cx.try_global::<ShotOpen>()
            .map(|s| s.0.clone())
            .unwrap_or_default(),
    );
    open.collect()
}

/// A scene's sessions open in a tab: its workspace sits under the screenshots' own root view, which `open_ids` can't
/// see.
#[cfg(feature = "ui-shots")]
pub(crate) struct ShotOpen(pub Vec<String>);

#[cfg(feature = "ui-shots")]
impl gpui::Global for ShotOpen {}

/// The recorded sessions now (none before the record is loaded).
pub(crate) fn entries(cx: &App) -> Vec<Entry> {
    cx.try_global::<Sessions>()
        .map(|s| s.record.entries().to_vec())
        .unwrap_or_default()
}

/// Sessions `ids` are gone (deleted, or their files were): out of the record.
pub(crate) fn forget(ids: &[String], cx: &mut App) {
    if !ids.is_empty() {
        change(cx, |record| record.remove(ids));
    }
}

/// How often the timer runs while fuxx is open.
const SWEEP_EVERY: Duration = Duration::from_secs(60 * 60);

/// How long each sweep waits before it runs: the first too, an hour after launch — by then the tabs the window
/// restores are in it, so a session one of them shows counts as open (at launch none is yet).
pub(crate) fn sweep_wait() -> Duration {
    SWEEP_EVERY
}

/// Deletes the sessions unused longer than the setting, every hour from an hour after launch (`sweep_wait`; off the
/// UI thread; the setting as it is each time).
pub(crate) fn start_sweeping(cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(sweep_wait()).await;
            let snapshot = cx.update(|cx| {
                let keep = cx
                    .try_global::<crate::appearance::Appearance>()
                    .map(|a| a.agent_sessions_keep)
                    .unwrap_or_default();
                (keep, entries(cx), open_ids(cx))
            });
            if let (keep @ (Keep::Day30 | Keep::Day90), entries, open) = snapshot {
                let tidied = cx
                    .background_executor()
                    .spawn(async move { tidy::take(&entries, Why::Sweep(keep), None, None, &open) })
                    .await;
                if !tidied.removed.is_empty() {
                    eprintln!(
                        "[fuxx] agent sessions: {} unused sessions deleted ({})",
                        tidied.removed.len(),
                        crate::temp_files::size_label(tidied.freed)
                    );
                    cx.update(|cx| forget(&tidied.removed, cx));
                }
            }
        }
    })
    .detach();
}

/// A fresh agent tab's `kind` made to resume session `id` (Show sessions' Resume).
pub(crate) fn resume_kind(
    kind: crate::layout_model::TabKind,
    id: String,
) -> crate::layout_model::TabKind {
    match kind {
        crate::layout_model::TabKind::Agent {
            provider,
            cwd,
            mode,
            title,
            model,
            effort,
            ..
        } => crate::layout_model::TabKind::Agent {
            provider,
            cwd,
            conversation: Some(id),
            mode,
            title,
            model,
            effort,
        },
        other => other,
    }
}
