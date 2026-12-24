//! Files on their way out to a chat app (a long answer as `output.md`): each one in a new folder of fuxx's scratch
//! folder that only you can read, removed as soon as the post is done (when the `OutFile` is dropped). Shared by the
//! Telegram and Discord adapters.

use crate::RemoteError;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// fuxx's scratch folder for outgoing files.
pub(crate) struct Outgoing {
    scratch: PathBuf,
    posts: AtomicU32,
}

/// One written file; its folder goes when this is dropped.
pub(crate) struct OutFile {
    folder: PathBuf,
    pub(crate) path: PathBuf,
}

impl Drop for OutFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Outgoing {
    pub(crate) fn new(scratch: PathBuf) -> Outgoing {
        Outgoing {
            scratch,
            posts: AtomicU32::new(0),
        }
    }

    /// `body` written as `name` (made safe for a file name).
    pub(crate) fn file(&self, name: &str, body: &str) -> Result<OutFile, RemoteError> {
        let n = self.posts.fetch_add(1, Ordering::Relaxed);
        let folder = self
            .scratch
            .join(format!("post-{}-{n}", std::process::id()));
        let file = OutFile {
            path: folder.join(file_name(name)),
            folder,
        };
        write_private(&file.folder, &file.path, body).map_err(|e| RemoteError::Api {
            code: 0,
            about: e.to_string(),
        })?;
        Ok(file)
    }
}

pub(crate) fn file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || ".-_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe.trim_matches('.').is_empty() {
        "file.md".into()
    } else {
        safe
    }
}

/// `body` written to `path` in a new folder only you can read.
fn write_private(folder: &Path, path: &Path, body: &str) -> std::io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    std::io::Write::write_all(&mut file, body.as_bytes())
}
