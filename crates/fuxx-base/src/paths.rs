//! Paths every part needs: your home folder, and a path shown under it as `~/…`. Must not: touch the disk.

use std::path::{Path, PathBuf};

/// `$HOME`; unset, empty or relative counts as absent (`home_from`). The one place fuxx reads it
/// (`source_scan` checks).
pub fn home() -> Option<PathBuf> {
    home_from(std::env::var_os("HOME"))
}

/// A `HOME` value as a home folder: none when unset, empty or relative (a cache or config written
/// there would land in whatever folder fuxx was started from).
pub fn home_from(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|p| p.is_absolute())
}

/// `path` as a row shows it: under your home folder (`home`) it starts with `~`.
pub fn home_relative(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
