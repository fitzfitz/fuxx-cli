//! The agent's own reason for an edit (M11ag Part 2): the turn's last text before the edit, kept
//! as plain characters to show under the changed lines.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use gpui::{BorrowAppContext, Global};

use fuxx_agent::providers::EditText;
use fuxx_text::edit_ledger::KEEP;
use fuxx_text::live_lines::AgentMark;

/// A reason is cut at this many characters.
pub const REASON_MAX: usize = 2000;

/// The text as a reason: whitespace runs become one space, the ends are trimmed, and it is cut
/// at `REASON_MAX` characters (on a character boundary). `None` if nothing is left. The
/// characters stay raw: no Markdown is read.
pub fn reason_text(raw: &str) -> Option<Arc<str>> {
    let mut out = String::new();
    for word in raw.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
        if out.chars().count() > REASON_MAX {
            break;
        }
    }
    if let Some((at, _)) = out.char_indices().nth(REASON_MAX) {
        out.truncate(at);
        out.truncate(out.trim_end().len());
    }
    if out.is_empty() {
        None
    } else {
        Some(out.into())
    }
}

/// What an edit that finished OK carries to the Workspace: the agent's reason, the id of the
/// message it came from (one reason, several edits), and the new text of each change.
#[derive(Clone, Debug, PartialEq)]
pub struct EditNote {
    pub reason: Arc<str>,
    pub reason_id: u64,
    pub texts: Vec<EditText>,
}

/// At most this many notes are kept for one file; past it the oldest goes.
pub const PER_FILE: usize = 200;
/// At most this many files have notes; past it the file added to least recently goes.
pub const FILES: usize = 2000;

/// One reason filed under changed lines: who, when (a clock string made once), the reason, which
/// reason it is (`"a{slot}:{reason_id}"`, so one reason shows once per file), and where in the
/// file the lines it is about were: their text and the first one's 0-based line.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u64,
    pub agent: AgentMark,
    pub clock: Arc<str>,
    pub reason: Arc<str>,
    pub reason_key: Arc<str>,
    pub anchor: Arc<Vec<String>>,
    pub hint: usize,
}

/// Why a reason waits the light way, which says what change it may be filed under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightKind {
    /// The agent gives no edit text: the reason is about its next change, whatever it is.
    NoText,
    /// The edit only removed text: the reason is about a change that only removed lines.
    Removed,
}

/// A reason waiting for a file tab to say which lines it is about (the light way: a pure
/// deletion, or an agent that gives no text).
#[derive(Clone, Debug)]
pub struct Light {
    pub kind: LightKind,
    pub agent: AgentMark,
    pub clock: Arc<str>,
    pub reason: Arc<str>,
    pub reason_key: Arc<str>,
    pub at: Instant,
}

struct FileNotes {
    notes: Arc<Vec<Note>>,
    generation: u64,
    /// When (in adds, store-wide) this file was last added to.
    last_added: u64,
}

/// The session's notes, per file, and the light reasons waiting. Not saved.
#[derive(Default)]
pub struct NoteStore {
    files: HashMap<PathBuf, FileNotes>,
    lights: HashMap<PathBuf, Vec<Light>>,
    next_id: u64,
    adds: u64,
}

impl Global for NoteStore {}

impl NoteStore {
    /// Files `note` under `path` (its id is the store's); the oldest of that file goes over
    /// `PER_FILE`, the file added to least recently goes over `FILES`.
    pub fn add(&mut self, path: PathBuf, mut note: Note) {
        self.next_id += 1;
        self.adds += 1;
        note.id = self.next_id;
        let entry = self.files.entry(path).or_insert_with(|| FileNotes {
            notes: Arc::new(Vec::new()),
            generation: 0,
            last_added: 0,
        });
        let notes = Arc::make_mut(&mut entry.notes);
        notes.push(note);
        if notes.len() > PER_FILE {
            notes.remove(0);
        }
        entry.generation += 1;
        entry.last_added = self.adds;
        if self.files.len() > FILES
            && let Some(oldest) = self
                .files
                .iter()
                .min_by_key(|(_, f)| f.last_added)
                .map(|(p, _)| p.clone())
        {
            self.files.remove(&oldest);
        }
    }

    /// The notes of `path`, oldest first.
    pub fn notes(&self, path: &Path) -> Arc<Vec<Note>> {
        self.files
            .get(path)
            .map_or_else(|| Arc::new(Vec::new()), |f| f.notes.clone())
    }

    /// How many adds `path` has had (a change tells a view to look again).
    pub fn generation(&self, path: &Path) -> u64 {
        self.files.get(path).map_or(0, |f| f.generation)
    }

    /// Leaves a reason for `path` to be taken by a file tab that sees `light.agent` change it.
    pub fn expect_light(&mut self, path: PathBuf, light: Light) {
        let pending = self.lights.entry(path).or_default();
        let now = light.at;
        pending.retain(|l| fresh(l, now));
        pending.push(light);
    }

    /// The newest pending reason of `agent` for `path` not older than `KEEP` at `now` that a
    /// change may take: any `NoText` one, and a `Removed` one only when the change removed
    /// lines alone (`removal_only`). Every pending one of that path and agent it could have
    /// taken is gone with it; a `Removed` one not taken stays, to expire.
    pub fn take_light(
        &mut self,
        path: &Path,
        agent: &str,
        removal_only: bool,
        now: Instant,
    ) -> Option<Light> {
        let pending = self.lights.get_mut(path)?;
        let mut taken: Option<Light> = None;
        pending.retain(|l| {
            if &*l.agent.name != agent || (l.kind == LightKind::Removed && !removal_only) {
                return true;
            }
            if fresh(l, now) && taken.as_ref().is_none_or(|t| l.at >= t.at) {
                taken = Some(l.clone());
            }
            false
        });
        if pending.is_empty() {
            self.lights.remove(path);
        }
        taken
    }
}

/// Whether `light` is not older than `KEEP` at `now`.
fn fresh(light: &Light, now: Instant) -> bool {
    now.saturating_duration_since(light.at) <= KEEP
}

/// Runs `f` on the app's store. A scene that never set the global gets an empty one.
pub fn update(cx: &mut gpui::App, f: impl FnOnce(&mut NoteStore)) {
    if !cx.has_global::<NoteStore>() {
        cx.set_global(NoteStore::default());
    }
    cx.update_global::<NoteStore, _>(|store, _| f(store));
}

/// Whether any of `texts` is looked for in the file (so the file is read at the finish): a pure
/// removal, a call with no note and an agent that gives no text need no read.
pub fn needs_read(texts: &[EditText]) -> bool {
    texts
        .iter()
        .any(|t| matches!(t, EditText::Inserted(_) | EditText::WholeFile))
}

/// The light reason an edit leaves for a path, from its `texts` and whether one of them was
/// found there (`anchored`): an agent that gives no text leaves a `NoText` one; an edit whose
/// texts found no lines and that removed text leaves a `Removed` one; any other leaves none (a
/// text found is a note already; one not found, or a call with no note, gives nothing).
pub fn light_kind(texts: &[EditText], anchored: bool) -> Option<LightKind> {
    if texts.is_empty() {
        Some(LightKind::NoText)
    } else if !anchored && texts.contains(&EditText::Removed) {
        Some(LightKind::Removed)
    } else {
        None
    }
}

/// Where `edit`'s new text is in `text` (the file as read at the finish): `Inserted` gives the
/// whole lines its first occurrence spans (without `\r`) and the first one's 0-based line;
/// `WholeFile` the first line and 0 (None for an empty file); `Removed`, and a text that is not
/// found, None.
pub fn anchor_in(text: &str, edit: &EditText) -> Option<(Vec<String>, usize)> {
    let (first, last) = match edit {
        EditText::Removed | EditText::NoNote => return None,
        EditText::WholeFile => {
            let line = text.lines().next()?;
            return Some((vec![line.trim_end_matches('\r').to_string()], 0));
        }
        EditText::Inserted(new) => {
            if new.is_empty() {
                return None;
            }
            let at = text.find(new.as_str())?;
            let line_of = |byte: usize| {
                text.as_bytes()[..byte]
                    .iter()
                    .filter(|&&b| b == b'\n')
                    .count()
            };
            (line_of(at), line_of(at + new.len() - 1))
        }
    };
    let lines: Vec<String> = text
        .lines()
        .skip(first)
        .take(last - first + 1)
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    (!lines.is_empty()).then_some((lines, first))
}

/// Where `anchor` is in `lines`: of every place its lines are found together, the one starting
/// nearest `hint` (a tie: the upper one). None when it isn't there (or is empty).
pub fn find_anchor(lines: &[&str], anchor: &[String], hint: usize) -> Option<Range<usize>> {
    if anchor.is_empty() || anchor.len() > lines.len() {
        return None;
    }
    let mut best: Option<usize> = None;
    for start in 0..=lines.len() - anchor.len() {
        let here = lines[start..start + anchor.len()]
            .iter()
            .zip(anchor)
            .all(|(line, want)| *line == want);
        if here && best.is_none_or(|b| start.abs_diff(hint) < b.abs_diff(hint)) {
            best = Some(start);
        }
    }
    best.map(|start| start..start + anchor.len())
}

/// A note placed in a text: the 0-based line it sits under (its anchor's last line).
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub note: Note,
    pub under: usize,
}

/// Where `notes` (oldest first, as the store keeps them) sit in `lines`, sorted by line.
/// None when it took past `deadline`.
///
/// Newest first: a note whose anchor isn't found is left out (it stays in the store, and comes
/// back with its text); one whose lines overlap a newer placed note's is hidden by it; then of
/// each reason only the topmost note stays.
pub fn place(notes: &[Note], lines: &[&str], deadline: Instant) -> Option<Vec<Placed>> {
    let mut found: Vec<(Range<usize>, &Note)> = Vec::new();
    for note in notes.iter().rev() {
        if Instant::now() >= deadline {
            return None;
        }
        let Some(at) = find_anchor(lines, &note.anchor, note.hint) else {
            continue;
        };
        let hidden = found
            .iter()
            .any(|(newer, _)| newer.start < at.end && at.start < newer.end);
        if !hidden {
            found.push((at, note));
        }
    }
    found.sort_by_key(|(at, _)| at.start);
    let mut placed: Vec<Placed> = Vec::new();
    for (at, note) in found {
        if placed.iter().any(|p| p.note.reason_key == note.reason_key) {
            continue;
        }
        placed.push(Placed {
            note: note.clone(),
            under: at.end - 1,
        });
    }
    placed.sort_by_key(|p| p.under);
    Some(placed)
}

#[cfg(test)]
#[path = "edit_notes_tests.rs"]
mod tests;
