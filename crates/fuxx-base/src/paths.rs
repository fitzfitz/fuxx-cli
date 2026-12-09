//! Paths every part needs: your home folder. Must not: touch the disk.

use std::path::PathBuf;

/// `$HOME`; unset or empty counts as absent.
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
