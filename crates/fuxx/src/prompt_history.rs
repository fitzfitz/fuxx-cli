//! Prompt history (a chore after M11ar): ↑/↓ in an agent tab's box bring back what you sent.
//!
//! Per folder: the tab's own prompts first (newest first; a resumed conversation's too), then
//! the prompts sent from that folder before, without repeats. The folders' lists live in
//! `prompt-history.jsonl` (next to the sessions file; `-dev` for a test build), one line per
//! send, appended off the UI thread; it is read and compacted once at app start, off the UI
//! thread, into `PromptHistory` (a GPUI global). Until then only the tab's own prompts are
//! offered. Pure but for `PromptHistory` and its file.

use std::path::{Path, PathBuf};

use gpui::{App, Global};
use serde::{Deserialize, Serialize};

/// The most prompts kept for one folder, the newest.
pub const PER_FOLDER: usize = 100;
/// The most folders kept, the most recently used.
pub const FOLDERS: usize = 40;
/// A prompt longer than this (in characters) isn't kept.
pub const MAX_CHARS: usize = 8_000;

/// One line of the file: a prompt sent from `folder` at `at` (Unix seconds).
#[derive(Serialize, Deserialize)]
struct Line {
    folder: String,
    text: String,
    at: u64,
}

/// The folders' prompts: the most recently used folder first, each folder's prompts newest
/// first (with when each was sent).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Store {
    folders: Vec<(String, Vec<(String, u64)>)>,
}

impl Store {
    /// `text` sent from `folder` at `at`: first in its folder (a repeat moves there), the
    /// folder first of all; past the caps the oldest prompts and least recently used folders
    /// go. An empty or oversized prompt isn't kept (false).
    pub fn record(&mut self, folder: &str, text: &str, at: u64) -> bool {
        if text.is_empty() || text.chars().count() > MAX_CHARS {
            return false;
        }
        let mut prompts = match self.folders.iter().position(|(f, _)| f == folder) {
            Some(i) => self.folders.remove(i).1,
            None => Vec::new(),
        };
        prompts.retain(|(t, _)| t != text);
        prompts.insert(0, (text.to_string(), at));
        prompts.truncate(PER_FOLDER);
        self.folders.insert(0, (folder.to_string(), prompts));
        self.folders.truncate(FOLDERS);
        true
    }

    /// `folder`'s prompts, newest first.
    pub fn prompts(&self, folder: &str) -> Vec<&str> {
        self.folders
            .iter()
            .find(|(f, _)| f == folder)
            .map(|(_, p)| p.iter().map(|(t, _)| t.as_str()).collect())
            .unwrap_or_default()
    }

    /// How many prompts are kept in all.
    pub fn kept(&self) -> usize {
        self.folders.iter().map(|(_, p)| p.len()).sum()
    }

    /// The file's text replayed, line by line (a line that isn't one is skipped), and how many
    /// lines it had.
    pub fn parse(text: &str) -> (Store, usize) {
        let mut store = Store::default();
        let mut lines = 0;
        for raw in text.lines().filter(|l| !l.trim().is_empty()) {
            lines += 1;
            if let Ok(line) = serde_json::from_str::<Line>(raw) {
                store.record(&line.folder, &line.text, line.at);
            }
        }
        (store, lines)
    }

    /// What is kept as the file's lines, in an order that replays to the same store: the least
    /// recently used folder first, each folder's prompts oldest first.
    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for (folder, prompts) in self.folders.iter().rev() {
            for (text, at) in prompts.iter().rev() {
                out.push_str(&line(folder, text, *at));
                out.push('\n');
            }
        }
        out
    }
}

/// One line of the file (without its newline).
pub fn line(folder: &str, text: &str, at: u64) -> String {
    serde_json::to_string(&Line {
        folder: folder.to_string(),
        text: text.to_string(),
        at,
    })
    .unwrap_or_default()
}

/// Whether a file of `lines` lines holding `kept` prompts is to be written again with only
/// those: once it holds twice what is kept.
pub fn needs_compaction(lines: usize, kept: usize) -> bool {
    lines > 0 && lines >= 2 * kept
}

/// A prompt as history keeps it: its pasted images' markers (`[Image #2]`) out, runs of spaces
/// made one, each line's ends trimmed, blank lines at either end dropped. None: nothing is
/// left (a prompt that was only an image).
pub fn tidy(text: &str) -> Option<String> {
    let mut rest = text;
    let mut stripped = String::with_capacity(text.len());
    while let Some(i) = rest.find("[Image #") {
        let after = &rest[i + "[Image #".len()..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && after[digits..].starts_with(']') {
            stripped.push_str(&rest[..i]);
            rest = &after[digits + 1..];
        } else {
            stripped.push_str(&rest[..i + 1]);
            rest = &rest[i + 1..];
        }
    }
    stripped.push_str(rest);
    let tidied = stripped
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n");
    let tidied = tidied.trim_matches('\n');
    (!tidied.is_empty()).then(|| tidied.to_string())
}

/// What ↑ walks: this tab's own prompts (`own`, oldest first as said), newest first, then the
/// folder's (`folder`, newest first), each tidied, without repeats.
pub fn entries(own: &[String], folder: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let own = own.iter().rev().filter_map(|t| tidy(t));
    let theirs = folder.iter().map(|t| t.to_string());
    for text in own.chain(theirs) {
        if !out.contains(&text) {
            out.push(text);
        }
    }
    out
}

/// Browsing the history from the box: the entries as they were when browsing began
/// (`snapshot`, newest first), which one is shown (`at`), what the box held before (`draft`,
/// put back past the newest) and the text put in the box (`shown`: once the box holds anything
/// else, it was edited and browsing is over).
#[derive(Clone, Debug, PartialEq)]
pub struct Recall {
    snapshot: Vec<String>,
    at: usize,
    draft: String,
    shown: String,
}

/// What ↓ shows: a newer entry, or the draft again (browsing is over).
#[derive(Clone, Debug, PartialEq)]
pub enum Newer {
    Show(String),
    Draft(String),
}

impl Recall {
    /// ↑ from the box holding `draft`: the newest entry that differs from it. None: there is
    /// none to show.
    pub fn begin(snapshot: Vec<String>, draft: &str) -> Option<Recall> {
        let at = snapshot.iter().position(|t| t != draft)?;
        Some(Recall {
            shown: snapshot[at].clone(),
            snapshot,
            at,
            draft: draft.to_string(),
        })
    }

    /// The entry in the box.
    pub fn shown(&self) -> &str {
        &self.shown
    }

    /// Whether the box (holding `text`) still shows the recalled entry, unedited.
    pub fn browsing(&self, text: &str) -> bool {
        text == self.shown
    }

    /// ↑ again: the next older entry; None at the oldest (it stays).
    pub fn older(&mut self) -> Option<&str> {
        let at = (self.at + 1..self.snapshot.len()).find(|&i| self.snapshot[i] != self.draft)?;
        self.at = at;
        self.shown = self.snapshot[at].clone();
        Some(&self.shown)
    }

    /// ↓: the next newer entry, or past the newest the draft.
    pub fn newer(&mut self) -> Newer {
        match (0..self.at).rev().find(|&i| self.snapshot[i] != self.draft) {
            Some(at) => {
                self.at = at;
                self.shown = self.snapshot[at].clone();
                Newer::Show(self.shown.clone())
            }
            None => Newer::Draft(self.draft.clone()),
        }
    }
}

/// The file, under `$HOME`: the sessions file's folder, `-dev` for a test build (as
/// `restore::state_path_for`).
pub fn history_path_for(home: &Path, dev: bool) -> PathBuf {
    let name = if dev {
        "prompt-history-dev.jsonl"
    } else {
        "prompt-history.jsonl"
    };
    home.join("Library/Application Support/fuxx").join(name)
}

/// This build's file; none in unit tests (they never touch your history) or without `$HOME`.
fn history_path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    crate::workspace::home_dir().map(|h| history_path_for(&h, cfg!(debug_assertions)))
}

/// Appends and the start's compaction take turns on the file (both on background threads).
static FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The run's copy of the folders' prompts: none until the file is read (`load`).
#[derive(Default)]
pub struct PromptHistory {
    store: Option<Store>,
    /// Scenes: the store is theirs, and nothing is read or written.
    no_files: bool,
}

impl Global for PromptHistory {}

impl PromptHistory {
    /// At app start: the file read and, when it holds twice what is kept, written again with
    /// only that, on the background executor; then the store is the run's. Never blocks.
    pub fn load(cx: &mut App) {
        let Some(path) = history_path() else {
            return;
        };
        let read = cx
            .background_executor()
            .spawn(async move { read_and_compact(&path) });
        cx.spawn(async move |cx| {
            let store = read.await;
            cx.update(|cx| {
                let history = cx.default_global::<PromptHistory>();
                if !history.no_files && history.store.is_none() {
                    history.store = Some(store);
                }
            });
        })
        .detach();
    }

    /// `folder`'s stored prompts, newest first; none before the file is read.
    pub fn prompts(folder: &str, cx: &App) -> Vec<String> {
        cx.try_global::<PromptHistory>()
            .and_then(|h| h.store.as_ref())
            .map(|s| s.prompts(folder).into_iter().map(String::from).collect())
            .unwrap_or_default()
    }

    /// `text`, sent from `folder`, kept (tidied; not when nothing is left or it is too long)
    /// and appended to the file off the UI thread (`write`: not for a scene's tab).
    pub fn record(folder: &str, text: &str, write: bool, cx: &mut App) {
        let Some(text) = tidy(text) else {
            return;
        };
        let at = now_secs();
        let history = cx.default_global::<PromptHistory>();
        let kept = match history.store.as_mut() {
            Some(store) => store.record(folder, &text, at),
            None => text.chars().count() <= MAX_CHARS,
        };
        if !kept || !write || history.no_files {
            return;
        }
        let Some(path) = history_path() else {
            return;
        };
        let line = line(folder, &text, at);
        cx.background_executor()
            .spawn(async move { append(&path, &line) })
            .detach();
    }

    /// The prompts a scene's tabs recall from (never read from or written to a file).
    #[cfg(feature = "ui-shots")]
    pub fn set_for_shots(folders: &[(&str, &[&str])], cx: &mut App) {
        let mut store = Store::default();
        // Each folder's oldest first, so the first named is the newest.
        for (folder, prompts) in folders.iter().rev() {
            for text in prompts.iter().rev() {
                store.record(folder, text, 0);
            }
        }
        let history = cx.default_global::<PromptHistory>();
        history.store = Some(store);
        history.no_files = true;
    }
}

/// The file's store, compacted in place when it holds twice what is kept. Blocking.
fn read_and_compact(path: &Path) -> Store {
    let _turn = FILE.lock();
    let Ok(text) = std::fs::read_to_string(path) else {
        return Store::default();
    };
    let (store, lines) = Store::parse(&text);
    if needs_compaction(lines, store.kept())
        && let Err(e) = fuxx_base::config::write_atomic(path, &store.to_jsonl())
    {
        eprintln!(
            "[fuxx] prompt history: couldn't compact {}: {e}",
            path.display()
        );
    }
    store
}

/// `line` added to the file's end (the folder made if needed). Blocking.
fn append(path: &Path, line: &str) {
    use std::io::Write;
    let _turn = FILE.lock();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| writeln!(f, "{line}"));
    if let Err(e) = written {
        eprintln!(
            "[fuxx] prompt history: couldn't save {}: {e}",
            path.display()
        );
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
#[path = "prompt_history_tests.rs"]
mod tests;
