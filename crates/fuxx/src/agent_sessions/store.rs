//! The record on disk (one small JSON file, written atomically), and deleting a session's files: only plain files and
//! folders inside the agent's own folder, links never followed or removed.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::model::Entry;

/// The sessions fuxx's agent tabs started or resumed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Record {
    entries: Vec<Entry>,
}

/// The file's shape.
#[derive(Serialize, Deserialize)]
struct File {
    sessions: Vec<Entry>,
}

impl Record {
    /// The record at `path`: empty when there is none; an unreadable one is moved aside (`….bad`) and logged, and a
    /// fresh one begun (a session fuxx doesn't know is never deleted, so nothing is lost by mistake).
    pub fn load(path: &Path) -> Record {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Record::default(),
            Err(e) => {
                eprintln!("[fuxx] agent sessions: {}: {e}", path.display());
                return Record::default();
            }
        };
        match serde_json::from_str::<File>(&text) {
            Ok(file) => Record {
                entries: file.sessions,
            },
            Err(e) => {
                let mut bad = path.as_os_str().to_owned();
                bad.push(".bad");
                let moved = std::fs::rename(path, &bad);
                eprintln!(
                    "[fuxx] agent sessions: {} unreadable ({e}), moved aside: {moved:?}",
                    path.display()
                );
                Record::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let file = File {
            sessions: self.entries.clone(),
        };
        let text = serde_json::to_string_pretty(&file).map_err(io::Error::other)?;
        fuxx_base::config::write_atomic(path, &text)
    }

    /// A tab started or resumed `entry`: a new id is added; a known one is seen again (and retitled), keeping when it
    /// started and whether it is from your setup.
    pub fn started(&mut self, entry: Entry) {
        match self.entries.iter_mut().find(|e| e.id == entry.id) {
            Some(known) => {
                known.seen = known.seen.max(entry.seen);
                if entry.title.is_some() {
                    known.title = entry.title;
                }
            }
            None => self.entries.push(entry),
        }
    }

    pub fn seen(&mut self, id: &str, now: u64) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            e.seen = e.seen.max(now);
        }
    }

    pub fn retitle(&mut self, id: &str, title: &str) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            e.title = Some(title.to_string());
        }
    }

    pub fn remove(&mut self, ids: &[String]) {
        self.entries.retain(|e| !ids.contains(&e.id));
    }

    pub fn retain(&mut self, keep: impl FnMut(&Entry) -> bool) {
        self.entries.retain(keep);
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

/// The record for a build: `-dev` for a debug one (as `prompt_history::history_path_for`). Data, not a setting: beside
/// the prompt history.
#[cfg_attr(feature = "ui-shots", allow(dead_code))] // the scenes use a record of their own
pub(crate) fn record_path(home: &Path, dev: bool) -> PathBuf {
    let name = if dev {
        "agent-sessions-dev.json"
    } else {
        "agent-sessions.json"
    };
    home.join("Library/Application Support/fuxx").join(name)
}

/// Deletes `files` (each a file or a folder) that really sit inside `home`: a link is never followed nor removed, and
/// a path leading outside `home` (through `..` or a linked folder) is left alone. The bytes freed — or, when any that is
/// there stays (left alone, or its delete failed), what stayed: the session isn't gone.
pub(crate) fn remove_files(home: &Path, files: &[PathBuf]) -> Result<u64, String> {
    let Ok(home) = home.canonicalize() else {
        return Ok(0);
    };
    let (mut freed, mut left) = (0, Vec::new());
    for path in files {
        match remove_one(&home, path) {
            Ok(bytes) => freed += bytes,
            Err(why) => left.push(format!("{} ({why})", path.display())),
        }
    }
    if left.is_empty() {
        Ok(freed)
    } else {
        Err(left.join(", "))
    }
}

/// Deletes `path` if it is inside `home`: its size, 0 if it isn't there; Err why it stays.
fn remove_one(home: &Path, path: &Path) -> Result<u64, String> {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Ok(0);
    };
    if meta.file_type().is_symlink() {
        return Err("a link".into());
    }
    let outside = || Err("outside the agent's folder".to_string());
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return outside();
    };
    let Ok(parent) = parent.canonicalize() else {
        return outside();
    };
    let real = parent.join(name);
    if !real.starts_with(home) || real == home {
        return outside();
    }
    let size = crate::temp_files::size_of(&real);
    let removed = if meta.is_dir() {
        std::fs::remove_dir_all(&real)
    } else {
        std::fs::remove_file(&real)
    };
    removed.map(|()| size).map_err(|e| e.to_string())
}
