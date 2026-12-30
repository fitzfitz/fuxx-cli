//! The agent box's folder picker (M11ak §2), its pure part: the Recent list fuxx keeps, the
//! folders fuxx knows (`KnownFolders`, a global the Workspace keeps up to date), and the rows the
//! picker shows for a search. The tab draws them (`agent_box.rs`).

use fuxx_ui::components::list::{self, Ends, FromNone, StepRule};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gpui::Global;

use fuxx_base::paths::home_relative;
use fuxx_text::fuzzy::fuzzy;

/// The most folders Recent keeps.
pub const RECENT_MAX: usize = 8;

/// The folders agent tabs and workspaces were opened in, newest first, each once, up to
/// `RECENT_MAX` (saved with the sessions file).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecentFolders {
    folders: Vec<PathBuf>,
}

impl RecentFolders {
    /// `folder` is the newest now (an older place of it goes).
    pub fn push(&mut self, folder: PathBuf) {
        self.folders.retain(|f| *f != folder);
        self.folders.insert(0, folder);
        self.folders.truncate(RECENT_MAX);
    }

    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// The list as the sessions file kept it (newest first); twins and any past
    /// `RECENT_MAX` go.
    pub fn from_saved(v: Vec<PathBuf>) -> RecentFolders {
        let mut recent = RecentFolders::default();
        // Oldest first, so each newer place of a folder wins.
        for folder in v.into_iter().rev() {
            recent.push(folder);
        }
        recent
    }
}

/// What the picker offers besides an agent's own list: Recent, and the folders of the
/// workspaces and saved sessions. The Workspace sets it whenever either changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KnownFolders {
    pub recent: Vec<PathBuf>,
    pub projects: Vec<PathBuf>,
}

impl Global for KnownFolders {}

/// Which folders the open picker may list are there to start in, as checked off the UI thread
/// (R10: listing reads no disk on a keystroke). A folder not checked yet is not listed until
/// it is; one check runs at a time.
#[derive(Debug, Default)]
pub struct FolderChecks {
    there: HashMap<PathBuf, bool>,
    checking: bool,
}

impl FolderChecks {
    /// Whether `folder` was found there.
    pub fn exists(&self, folder: &Path) -> bool {
        self.there.get(folder) == Some(&true)
    }

    /// The folders of `folders` not checked yet (each once), to check now; None when there are
    /// none or a check runs already (its end asks again).
    pub fn begin(&mut self, folders: &[PathBuf]) -> Option<Vec<PathBuf>> {
        if self.checking {
            return None;
        }
        let mut new: Vec<PathBuf> = Vec::new();
        for folder in folders {
            if !self.there.contains_key(folder) && !new.contains(folder) {
                new.push(folder.clone());
            }
        }
        self.checking = !new.is_empty();
        self.checking.then_some(new)
    }

    /// Whether each of `folders` is a folder. Reads the disk: call it off the UI thread.
    pub fn check(folders: Vec<PathBuf>) -> Vec<(PathBuf, bool)> {
        folders
            .into_iter()
            .map(|f| {
                let there = f.is_dir();
                (f, there)
            })
            .collect()
    }

    /// A check's answers are in.
    pub fn done(&mut self, found: Vec<(PathBuf, bool)>) {
        self.there.extend(found);
        self.checking = false;
    }
}

/// One row of the picker.
#[derive(Clone, Debug, PartialEq)]
pub enum PickerRow {
    Heading(&'static str),
    /// A folder, as shown (`~/…`, what a search matches), ✓ when the agent is in it; drawn as
    /// its `name` over its `place` (the 2026-11-25 chores, mockup A), with ⌘`shortcut` when it
    /// is one of Recent's.
    Folder {
        path: PathBuf,
        shown: String,
        name: String,
        place: String,
        current: bool,
        shortcut: Option<u8>,
    },
    /// `This Computer ▸`: the folders fuxx and the agent know, beside the picker.
    ThisComputer,
    /// `New Project`: the folder panel.
    NewProject,
    /// `No Project`: your home folder.
    NoProject,
}

/// The rows' words.
pub const RECENT: &str = "Recent";
pub const THIS_COMPUTER: &str = "This Computer";
pub const NEW_PROJECT: &str = "New Project";
pub const NO_PROJECT: &str = "No Project";

/// `path` as a folder row.
pub fn folder_row(path: &Path, current: &Path, home: Option<&Path>) -> PickerRow {
    let (name, place) = folder_words(path, home);
    PickerRow::Folder {
        path: path.to_path_buf(),
        shown: home_relative(path, home),
        name,
        place,
        current: path == current,
        shortcut: None,
    }
}

/// A folder's two lines (the 2026-11-25 chores, mockup A: nothing cut from the left): its name,
/// and where it lives (`~/…`); your home folder reads "Home" in `~`.
pub fn folder_words(path: &Path, home: Option<&Path>) -> (String, String) {
    if home == Some(path) {
        return ("Home".into(), "~".into());
    }
    let Some(name) = path.file_name() else {
        return (path.to_string_lossy().into_owned(), String::new());
    };
    let place = path
        .parent()
        .map(|p| home_relative(p, home))
        .unwrap_or_default();
    (name.to_string_lossy().into_owned(), place)
}

/// The row ↑ (`down` false) or ↓ moves to from `at` (none: from before the first): the next one
/// you can pick, never a heading; at an end it stays.
pub fn moved(rows: &[PickerRow], at: Option<usize>, down: bool) -> Option<usize> {
    let pickable: Vec<usize> = (0..rows.len())
        .filter(|&i| !matches!(rows[i], PickerRow::Heading(_)))
        .collect();
    let rule = StepRule {
        ends: Ends::Clamp,
        from_none: FromNone::First,
        selectable: Some(&pickable),
    };
    list::step(at, rows.len(), if down { 1 } else { -1 }, &rule).or(at)
}

/// Where the row at `at` of `old` is in `new`, the same rows made again: a folder's by its path (its first place).
pub fn still_at(old: &[PickerRow], at: usize, new: &[PickerRow]) -> Option<usize> {
    let was = old.get(at)?;
    let same = |row: &PickerRow| match (was, row) {
        (PickerRow::Folder { path: a, .. }, PickerRow::Folder { path: b, .. }) => a == b,
        _ => was == row,
    };
    // Where it was, if it is still there: a folder can be listed twice.
    (new.get(at).is_some_and(same).then_some(at)).or_else(|| new.iter().position(same))
}

/// The picker's rows for `query`. With none: Recent (its folders that `exists`), then This
/// Computer ▸, New Project and No Project. With one, every section is filtered (fuzzy, on the
/// shown path or the row's words): Recent's folders, This Computer's (`computer`, those not in
/// Recent) under their own heading, New Project, No Project; a section left empty loses its
/// heading.
pub fn picker_rows(
    query: &str,
    recent: &[PathBuf],
    computer: &[PathBuf],
    current: &Path,
    home: Option<&Path>,
    exists: impl Fn(&Path) -> bool,
) -> Vec<PickerRow> {
    let query = query.trim();
    let found = |words: &str| query.is_empty() || fuzzy(query, words).is_some();
    let folders = |list: &[PathBuf], skip: &[PathBuf]| -> Vec<PickerRow> {
        list.iter()
            .filter(|f| !skip.contains(f) && exists(f))
            .map(|f| folder_row(f, current, home))
            .filter(|row| matches!(row, PickerRow::Folder { shown, .. } if found(shown)))
            .collect()
    };
    let mut rows = Vec::new();
    let mut section = |heading: &'static str, found: Vec<PickerRow>| {
        if !found.is_empty() {
            rows.push(PickerRow::Heading(heading));
            rows.extend(found);
        }
    };
    // Recent's rows carry ⌘1… (the 2026-11-25 chores).
    let mut recents = folders(recent, &[]);
    for (i, row) in recents.iter_mut().enumerate() {
        if let PickerRow::Folder { shortcut, .. } = row {
            *shortcut = u8::try_from(i + 1).ok().filter(|n| *n <= 9);
        }
    }
    section(RECENT, recents);
    if query.is_empty() {
        rows.push(PickerRow::ThisComputer);
    } else {
        section(THIS_COMPUTER, folders(computer, recent));
    }
    rows.extend(
        [
            (PickerRow::NewProject, NEW_PROJECT),
            (PickerRow::NoProject, NO_PROJECT),
        ]
        .into_iter()
        .filter(|(_, words)| found(words))
        .map(|(row, _)| row),
    );
    rows
}

/// This Computer's folders: the workspaces' and saved sessions' (`projects`) and the agent's own
/// (`agent_known`), each once, in the order of their paths (as shown: those under your home
/// sort together).
pub fn computer_folders(projects: &[PathBuf], agent_known: &[PathBuf]) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = projects.iter().chain(agent_known).cloned().collect();
    all.sort_by(|a, b| a.as_os_str().cmp(b.as_os_str()));
    all.dedup();
    all
}

#[cfg(test)]
#[path = "folder_picker_tests.rs"]
mod tests;
