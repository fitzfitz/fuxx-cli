//! Where Gemini CLI keeps a session (M11az, Gemini 0.72.0): `tmp/<project>/chats/session-<time>-<id first 8>.jsonl`,
//! whose first line holds the full id (`{"sessionId":…}`), with `chats/<id>/` and `tool-outputs/session-<id>/` beside.
//! Deleted by its files. Only an id's shape is joined into a path; the chat files are only read, never written.

use super::{DeleteWay, SessionWays};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

pub(crate) static SESSIONS: SessionWays = SessionWays {
    files: chat_files,
    delete: by_files,
};

fn by_files(_id: &str) -> DeleteWay {
    DeleteWay::Files
}

/// Session `id`'s files under Gemini's folder `home`, in whichever project folder holds them.
fn chat_files(home: &Path, _project: &Path, id: &str) -> Vec<PathBuf> {
    if !super::uuid_shaped(id) {
        return Vec::new();
    }
    let tail = format!("-{}.jsonl", &id[..8]);
    let Ok(projects) = std::fs::read_dir(home.join("tmp")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for project in projects.flatten() {
        let dir = project.path();
        let chats = dir.join("chats");
        if let Ok(files) = std::fs::read_dir(&chats) {
            out.extend(files.flatten().map(|f| f.path()).filter(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("session-") && name.ends_with(&tail) && holds(path, id)
            }));
        }
        let beside = [
            chats.join(id),
            dir.join("tool-outputs").join(format!("session-{id}")),
        ];
        out.extend(
            beside
                .into_iter()
                .filter(|p| std::fs::symlink_metadata(p).is_ok()),
        );
    }
    out
}

/// Whether chat file `path`'s first line names session `id` (read at most 64 KB).
fn holds(path: &Path, id: &str) -> bool {
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let mut first = String::new();
    if BufReader::new(file.take(64 * 1024))
        .read_line(&mut first)
        .is_err()
    {
        return false;
    }
    serde_json::from_str::<serde_json::Value>(&first)
        .is_ok_and(|head| head["sessionId"].as_str() == Some(id))
}
