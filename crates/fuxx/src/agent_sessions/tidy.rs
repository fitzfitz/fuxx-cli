//! What the Sessions group shows and what Clean, Delete and the timer take: per-agent summaries, the words, the facts
//! read from the machine (open in a tab, held by a process, last used), and the deleting. The reading and deleting
//! are blocking: off the UI thread.

use std::collections::{HashMap, HashSet};

use super::delete::{delete, files, size};
use super::model::{Entry, Facts, Why, takes};
use crate::workspace_agent::{Classic, Holder, conversation_holder};
use fuxx_agent::providers::{DeleteWay, by_name};
use fuxx_term::procs::Proc;

/// The agents' order in Settings.
const ORDER: [&str; 4] = ["claude", "codex", "gemini", "opencode"];

/// One agent's row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Summary {
    pub agent: String,
    pub count: usize,
    pub open: usize,
    /// None: unknown (opencode, or not measured yet).
    pub size: Option<u64>,
}

/// A row per agent with sessions, in Settings' order (size not measured).
pub(crate) fn summaries(entries: &[Entry], open: &HashSet<String>) -> Vec<Summary> {
    ORDER
        .iter()
        .filter_map(|&agent| {
            let mine: Vec<&Entry> = entries.iter().filter(|e| e.agent == agent).collect();
            (!mine.is_empty()).then(|| Summary {
                agent: agent.to_string(),
                count: mine.len(),
                open: mine.iter().filter(|e| open.contains(&e.id)).count(),
                size: None,
            })
        })
        .collect()
}

/// "42 sessions · 3 open", "1 session".
pub(crate) fn row_line(count: usize, open: usize) -> String {
    let sessions = if count == 1 {
        "1 session".to_string()
    } else {
        format!("{count} sessions")
    };
    if open > 0 {
        format!("{sessions} · {open} open")
    } else {
        sessions
    }
}

/// The question before deleting `n` sessions of `size` bytes (unknown: left out).
pub(crate) fn ask_text(n: usize, size: Option<u64>) -> String {
    let what = if n == 1 {
        "1 session".to_string()
    } else {
        format!("{n} sessions")
    };
    let size = size.map_or(String::new(), |s| {
        format!(" ({})", crate::temp_files::size_label(s))
    });
    let they = if n == 1 { "It" } else { "They" };
    format!("Delete {what}{size}? {they} can't be resumed.")
}

/// The entries `why` takes: of agent `only`, among `ids`, as `facts` say now.
pub(crate) fn chosen<'a>(
    entries: &'a [Entry],
    why: Why,
    only: Option<&str>,
    ids: Option<&[String]>,
    facts: impl Fn(&Entry) -> Option<Facts>,
    now: u64,
) -> Vec<&'a Entry> {
    entries
        .iter()
        .filter(|e| only.is_none_or(|agent| e.agent == agent))
        .filter(|e| ids.is_none_or(|ids| ids.contains(&e.id)))
        .filter(|e| takes(e, facts(e).as_ref(), now, why))
        .collect()
}

/// What fuxx knows about `entry` now, with the process list `table` (none: nothing is known, nothing goes).
fn facts_of(table: Option<&[Proc]>, open: &HashSet<String>, entry: &Entry) -> Option<Facts> {
    let table = table?;
    // An account removed since: nothing of its is left to delete, and its agent's own delete would make it again.
    if !entry.home.exists() {
        return None;
    }
    let held = by_name(&entry.agent).is_some_and(|p| {
        conversation_holder(Some(table), p, &entry.id, &[], &Classic::Closed) == Holder::Held
    });
    let newest = files(entry)
        .iter()
        .filter_map(|f| std::fs::symlink_metadata(f).and_then(|m| m.modified()).ok())
        .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .max()
        .unwrap_or(0);
    Some(Facts {
        open: open.contains(&entry.id),
        held,
        used: newest.max(entry.seen),
    })
}

/// What `why` would take now, and their size (unknown if any's is). Blocking.
pub(crate) fn plan(
    entries: &[Entry],
    why: Why,
    only: Option<&str>,
    ids: Option<&[String]>,
    open: &HashSet<String>,
) -> (Vec<String>, Option<u64>) {
    let table = fuxx_term::procs::ps_table();
    let facts = |e: &Entry| facts_of(table.as_deref(), open, e);
    let taken = chosen(entries, why, only, ids, facts, super::now());
    let size = taken.iter().map(|e| size(e)).sum::<Option<u64>>();
    (taken.into_iter().map(|e| e.id.clone()).collect(), size)
}

/// What a take did.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Tidied {
    pub removed: Vec<String>,
    pub freed: u64,
    /// The first failure's words, if any failed.
    pub failed: Option<String>,
}

/// Deletes what `why` takes now (the rules checked again, as `plan` was a moment ago). Blocking.
pub(crate) fn take(
    entries: &[Entry],
    why: Why,
    only: Option<&str>,
    ids: Option<&[String]>,
    open: &HashSet<String>,
) -> Tidied {
    let table = fuxx_term::procs::ps_table();
    let facts = |e: &Entry| facts_of(table.as_deref(), open, e);
    let mut tidied = Tidied::default();
    for entry in chosen(entries, why, only, ids, facts, super::now()) {
        match delete(entry) {
            Ok(freed) => {
                tidied.removed.push(entry.id.clone());
                tidied.freed += freed;
            }
            Err(e) => {
                eprintln!("[fuxx] agent sessions: {} {}: {e}", entry.agent, entry.id);
                tidied.failed.get_or_insert(e);
            }
        }
    }
    tidied
}

/// Each session's size, and the ones whose files are gone (deleted outside fuxx; never one open). Blocking.
pub(crate) fn measure(
    entries: &[Entry],
    open: &HashSet<String>,
) -> (HashMap<String, Option<u64>>, Vec<String>) {
    let mut sizes = HashMap::new();
    let mut gone = Vec::new();
    for entry in entries {
        let by_files = by_name(&entry.agent)
            .is_some_and(|p| !matches!(p.delete_way(&entry.id), DeleteWay::Run(_)));
        let emptied = by_files && !open.contains(&entry.id) && files(entry).is_empty();
        if !entry.home.exists() || emptied {
            gone.push(entry.id.clone());
            continue;
        }
        sizes.insert(entry.id.clone(), size(entry));
    }
    (sizes, gone)
}

/// One session in Show sessions.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ListRow {
    pub id: String,
    /// Its title, else "Untitled".
    pub title: String,
    /// "Today", "Dec 5"…: when it was last used.
    pub when: String,
    pub size: Option<u64>,
    pub open: bool,
    pub from_setup: bool,
    pub project: std::path::PathBuf,
}

impl ListRow {
    /// Only a session not open in a tab can be ticked.
    pub(crate) fn tickable(&self) -> bool {
        !self.open
    }

    /// Resume is there for a session not open in a tab, and pressable unless it is being deleted.
    pub(crate) fn resumable(&self, deleting: &HashSet<String>) -> bool {
        !self.open && !deleting.contains(&self.id)
    }
}

/// One project's sessions for an agent: its folder, the folder's name as written, and its rows, newest first.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) struct ProjectGroup {
    pub path: std::path::PathBuf,
    pub name: String,
    pub rows: Vec<ListRow>,
}

/// `agent`'s sessions as rows, newest first.
fn rows_newest(
    entries: &[Entry],
    agent: &str,
    open: &HashSet<String>,
    sizes: &HashMap<String, Option<u64>>,
    now: u64,
    utc_offset: i64,
) -> Vec<ListRow> {
    let mut mine: Vec<&Entry> = entries.iter().filter(|e| e.agent == agent).collect();
    mine.sort_by_key(|e| std::cmp::Reverse(e.seen));
    mine.into_iter()
        .map(|e| ListRow {
            id: e.id.clone(),
            title: e.title.clone().unwrap_or_else(|| "Untitled".into()),
            when: date_label(e.seen, now, utc_offset),
            size: sizes.get(&e.id).copied().flatten(),
            open: open.contains(&e.id),
            from_setup: e.from_setup,
            project: e.project.clone(),
        })
        .collect()
}

/// A folder's name as written (its whole path when it has none).
fn folder_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into(),
    )
}

/// `agent`'s sessions by project folder (the whole path, so two folders of one name stay apart), newest first, the
/// projects by their newest.
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) fn project_groups(
    entries: &[Entry],
    agent: &str,
    open: &HashSet<String>,
    sizes: &HashMap<String, Option<u64>>,
    now: u64,
    utc_offset: i64,
) -> Vec<ProjectGroup> {
    let mut groups: Vec<ProjectGroup> = Vec::new();
    for row in rows_newest(entries, agent, open, sizes, now, utc_offset) {
        match groups.iter_mut().find(|g| g.path == row.project) {
            Some(group) => group.rows.push(row),
            None => groups.push(ProjectGroup {
                path: row.project.clone(),
                name: folder_name(&row.project),
                rows: vec![row],
            }),
        }
    }
    groups
}

/// `agent`'s sessions by project (the folder's name in capitals; folders of one name together), newest first, the
/// projects by their newest.
pub(crate) fn list_rows(
    entries: &[Entry],
    agent: &str,
    open: &HashSet<String>,
    sizes: &HashMap<String, Option<u64>>,
    now: u64,
    utc_offset: i64,
) -> Vec<(String, Vec<ListRow>)> {
    let mut groups: Vec<(String, Vec<ListRow>)> = Vec::new();
    for row in rows_newest(entries, agent, open, sizes, now, utc_offset) {
        let heading = folder_name(&row.project).to_uppercase();
        match groups.iter_mut().find(|(h, _)| *h == heading) {
            Some((_, rows)) => rows.push(row),
            None => groups.push((heading, vec![row])),
        }
    }
    groups
}

/// "Today", "Yesterday", "Dec 5", or "Dec 5, 2025" in another year — in your time zone (`utc_offset` seconds east).
pub(crate) fn date_label(secs: u64, now: u64, utc_offset: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let day = crate::activity::local_day(secs as i64, utc_offset);
    let today = crate::activity::local_day(now as i64, utc_offset);
    match today - day {
        0 => return "Today".into(),
        1 => return "Yesterday".into(),
        _ => {}
    }
    let (y, m, d) = fuxx_base::dates::civil_date(day);
    let month = MONTHS[(m - 1) as usize];
    if y == fuxx_base::dates::civil_date(today).0 {
        format!("{month} {d}")
    } else {
        format!("{month} {d}, {y}")
    }
}

/// The list's foot: "2 selected · 47.0 MB" (the size left out when unknown).
pub(crate) fn foot_text(n: usize, size: Option<u64>) -> String {
    match size {
        Some(size) => format!("{n} selected · {}", crate::temp_files::size_label(size)),
        None => format!("{n} selected"),
    }
}
