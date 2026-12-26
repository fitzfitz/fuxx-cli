//! A release number, and reading one: from a tag or from what a program prints for `--version`. Must not: know whose
//! version it is.

use std::fmt;

/// A release number: major, minor, patch. Compares field by field, so 0.10.0 is newer than 0.9.0.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Version(pub u64, pub u64, pub u64);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Reads `0.3.0` or `v0.3.0`. Anything else (two parts, a suffix like `-beta`, junk) is None.
pub fn parse_version(s: &str) -> Option<Version> {
    let s = s.strip_prefix('v').unwrap_or(s);
    let mut parts = s.split('.');
    let mut next = || {
        let p = parts.next()?;
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        p.parse::<u64>().ok()
    };
    let v = Version(next()?, next()?, next()?);
    parts.next().is_none().then_some(v)
}

/// The version in what a program prints for `--version` (`codex-cli 0.180.0`): the first word that is one.
pub fn version_in(printed: &str) -> Option<Version> {
    printed.split_whitespace().find_map(parse_version)
}

#[cfg(test)]
#[path = "version_tests.rs"]
mod tests;
