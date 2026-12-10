//! A file's changes as the text code sees them (Arch 2a): each line's change against the last commit,
//! the counts for the header chip, and a file's whole diff; read from `git diff` output, which the git
//! code produces. Pure.

/// A line's state against HEAD, as the change bar shows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineChange {
    Added,
    Changed,
    /// Lines were removed just after this (1-based) line; 0 is above the first line.
    DeletedAfter,
}

/// A `-U0` diff's hunks as per-line changes (1-based new line numbers). For `@@ -a,b +c,d @@`
/// (a count left out is 1): b = 0 is d Added lines from c; d = 0 is a deletion after line c;
/// else min(b, d) Changed lines from c, then the rest of d Added.
pub fn parse_hunks(diff: &str) -> Vec<(usize, LineChange)> {
    fn range(part: &str) -> Option<(usize, usize)> {
        let part = part.get(1..)?;
        match part.split_once(',') {
            Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
            None => Some((part.parse().ok()?, 1)),
        }
    }
    let mut out = Vec::new();
    for line in diff.lines().filter(|l| l.starts_with("@@ ")) {
        let mut parts = line.split(' ').skip(1);
        let (Some(old), Some(new)) = (parts.next(), parts.next()) else {
            continue;
        };
        let (Some((_, b)), Some((c, d))) = (range(old), range(new)) else {
            continue;
        };
        if d == 0 {
            out.push((c, LineChange::DeletedAfter));
            continue;
        }
        let changed = b.min(d);
        for i in 0..d {
            let kind = if i < changed {
                LineChange::Changed
            } else {
                LineChange::Added
            };
            out.push((c + i, kind));
        }
    }
    out
}

/// A file's changes against HEAD: the per-line marks and the counts for the header chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineChanges {
    pub lines: Vec<(usize, LineChange)>,
    pub added: usize,
    pub removed: usize,
    /// Untracked, or no commits yet: every line is added.
    pub new: bool,
}

/// (added, removed) lines of a `-U0` diff: the sum of the new and old counts in its
/// `@@ -a,b +c,d @@` headers (a count left out is 1).
pub fn hunk_counts(diff: &str) -> (usize, usize) {
    let count = |part: &str| -> Option<usize> {
        match part.get(1..)?.split_once(',') {
            Some((_, n)) => n.parse().ok(),
            None => part.get(1..)?.parse::<usize>().ok().map(|_| 1),
        }
    };
    let mut totals = (0, 0);
    for line in diff.lines().filter(|l| l.starts_with("@@ ")) {
        let mut parts = line.split(' ').skip(1);
        if let (Some(old), Some(new)) = (parts.next(), parts.next())
            && let (Some(b), Some(d)) = (count(old), count(new))
        {
            totals.0 += d;
            totals.1 += b;
        }
    }
    totals
}

/// What git says about one file's change against the last commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileDiff {
    /// `git diff HEAD`'s output (empty: the file is unchanged).
    Unified(String),
    /// Untracked, or no commits yet: the whole file is new (the caller reads it from disk).
    AllAdded,
    Binary,
}

pub mod cards;
pub mod rows;
