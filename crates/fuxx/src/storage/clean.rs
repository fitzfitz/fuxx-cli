//! The downloaded updates' Clean (M11be): empties `Caches/fuxx/update` (the last update's zip,
//! unpacked app and swap script), never while an update downloads. Blocks: off the UI thread.

use std::path::Path;

/// Empties `dir` (the folder stays), not following links; the space freed. Refused while an
/// update is `downloading`.
pub(crate) fn clean_updates(dir: &Path, downloading: bool) -> Result<u64, String> {
    if downloading {
        return Err("An update is downloading.".to_string());
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e.to_string()),
    };
    let mut freed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let size = fuxx_base::disk::disk_usage(&path);
        // `file_type` doesn't follow a link: a link is removed as a file, never what it points at.
        let gone = match entry.file_type() {
            Ok(t) if t.is_dir() => std::fs::remove_dir_all(&path),
            _ => std::fs::remove_file(&path),
        };
        match gone {
            Ok(()) => freed += size,
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(freed)
}

#[cfg(test)]
#[path = "clean_tests.rs"]
mod tests;
