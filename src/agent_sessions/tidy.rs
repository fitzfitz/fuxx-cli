//! What the Sessions group shows and what Clean, Delete and the timer take: per-agent summaries, the words, the facts
//! read from the machine (open in a tab, held by a process, last used), and the deleting. The reading and deleting
//! are blocking: off the UI thread.

use std::collections::{HashMap, HashSet};

use super::delete::{delete, files, size};
use super::model::{Entry, Facts, Why, takes};
use crate::procs::Proc;
use crate::providers::{DeleteWay, by_name};
use crate::workspace_agent::{Classic, Holder, conversation_holder};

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
    let table = crate::procs::ps_table();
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
    let table = crate::procs::ps_table();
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
        if by_files && !open.contains(&entry.id) && files(entry).is_empty() {
            gone.push(entry.id.clone());
            continue;
        }
        sizes.insert(entry.id.clone(), size(entry));
    }
    (sizes, gone)
}
