//! Paths every part needs: your home folder, and a path shown under it as `~/…`. Must not: touch the disk.

use std::path::{Path, PathBuf};

/// `$HOME`; unset or empty counts as absent.
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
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
