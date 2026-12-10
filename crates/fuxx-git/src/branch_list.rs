//! The branch switcher's pure model (note 66 §2-§3): parse `git for-each-ref`, build and filter
//! the rows, and the copy shown in the modal. No git, no GPUI.

use fuxx_text::fuzzy as palette_match;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    /// Short sha.
    Detached(String),
    /// Branch name of a repo with no commits yet.
    Unborn(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Track {
    None,
    Even,
    Diverged { ahead: u32, behind: u32 },
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalRef {
    pub name: String,
    /// e.g. `origin/foo`.
    pub upstream: Option<String>,
    pub track: Track,
    pub date: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteRef {
    /// Without the `origin/` prefix.
    pub name: String,
    pub date: i64,
}

pub(crate) fn parse_track(s: &str) -> Track {
    let inner = s.trim().trim_start_matches('[').trim_end_matches(']');
    if inner.is_empty() {
        return Track::Even;
    }
    if inner == "gone" {
        return Track::Gone;
    }
    let (mut ahead, mut behind) = (0, 0);
    for part in inner.split(',') {
        let mut w = part.split_whitespace();
        match (w.next(), w.next().and_then(|n| n.parse::<u32>().ok())) {
            (Some("ahead"), Some(n)) => ahead = n,
            (Some("behind"), Some(n)) => behind = n,
            _ => {}
        }
    }
    if ahead == 0 && behind == 0 {
        Track::Even
    } else {
        Track::Diverged { ahead, behind }
    }
}

/// Parse `git for-each-ref --format='%(refname)%00%(upstream)%00%(upstream:track)%00%(committerdate:unix)'
/// refs/heads refs/remotes/origin`. `refs/remotes/origin/HEAD` is dropped.
pub fn parse_refs(out: &str) -> (Vec<LocalRef>, Vec<RemoteRef>) {
    let (mut locals, mut remotes) = (Vec::new(), Vec::new());
    for line in out.lines() {
        let mut f = line.split('\0');
        let (Some(refname), Some(upstream), Some(track), Some(date)) =
            (f.next(), f.next(), f.next(), f.next())
        else {
            continue;
        };
        let date = date.trim().parse::<i64>().unwrap_or(0);
        if let Some(name) = refname.strip_prefix("refs/heads/") {
            let (upstream, track) = if upstream.is_empty() {
                (None, Track::None)
            } else {
                let short = upstream.strip_prefix("refs/remotes/").unwrap_or(upstream);
                (Some(short.to_string()), parse_track(track))
            };
            locals.push(LocalRef {
                name: name.into(),
                upstream,
                track,
                date,
            });
        } else if let Some(name) = refname.strip_prefix("refs/remotes/origin/")
            && name != "HEAD"
        {
            remotes.push(RemoteRef {
                name: name.into(),
                date,
            });
        }
    }
    (locals, remotes)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Local(String),
    Origin(String),
}

impl Target {
    pub fn name(&self) -> &str {
        match self {
            Target::Local(n) | Target::Origin(n) => n,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    Current,
    Even,
    Diverged { ahead: u32, behind: u32 },
    LocalOnly,
    UpstreamGone,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub target: Target,
    pub label: String,
    pub mark: Mark,
    /// Files the switch would clobber (`Some(n)` only when the branch has a conflict entry).
    pub conflict: Option<usize>,
    pub origin_section: bool,
}

fn diverged_or_even(ahead: u32, behind: u32) -> Mark {
    if ahead == 0 && behind == 0 {
        Mark::Even
    } else {
        Mark::Diverged { ahead, behind }
    }
}

/// The list: the current row first, local branches by date (newest first), then the ORIGIN
/// rows (those with no same-named local branch) by date. `pushed` is ahead/behind for local
/// branches with no upstream but a same-named `origin/<name>`.
pub fn rows(
    head: &Head,
    local: &[LocalRef],
    origin: &[RemoteRef],
    pushed: &HashMap<String, (u32, u32)>,
    conflicts: &HashMap<String, usize>,
) -> Vec<Row> {
    let mut out = Vec::new();
    let current_name = match head {
        Head::Branch(n) | Head::Unborn(n) => {
            out.push(Row {
                target: Target::Local(n.clone()),
                label: n.clone(),
                mark: Mark::Current,
                conflict: None,
                origin_section: false,
            });
            Some(n.as_str())
        }
        Head::Detached(sha) => {
            out.push(Row {
                target: Target::Local(sha.clone()),
                label: format!("detached at {sha}"),
                mark: Mark::Current,
                conflict: None,
                origin_section: false,
            });
            None
        }
    };
    let mut locals: Vec<&LocalRef> = local
        .iter()
        .filter(|l| Some(l.name.as_str()) != current_name)
        .collect();
    locals.sort_by_key(|l| std::cmp::Reverse(l.date));
    for l in locals {
        let mark = match &l.track {
            Track::Even => Mark::Even,
            Track::Diverged { ahead, behind } => Mark::Diverged {
                ahead: *ahead,
                behind: *behind,
            },
            Track::Gone => Mark::UpstreamGone,
            Track::None => match pushed.get(&l.name) {
                Some(&(a, b)) => diverged_or_even(a, b),
                None => Mark::LocalOnly,
            },
        };
        out.push(Row {
            target: Target::Local(l.name.clone()),
            label: l.name.clone(),
            mark,
            conflict: conflicts.get(&l.name).copied(),
            origin_section: false,
        });
    }
    let have: HashSet<&str> = local
        .iter()
        .map(|l| l.name.as_str())
        .chain(current_name)
        .collect();
    let mut remotes: Vec<&RemoteRef> = origin
        .iter()
        .filter(|r| !have.contains(r.name.as_str()))
        .collect();
    remotes.sort_by_key(|r| std::cmp::Reverse(r.date));
    for r in remotes {
        out.push(Row {
            target: Target::Origin(r.name.clone()),
            label: r.name.clone(),
            mark: Mark::None,
            conflict: conflicts.get(&r.name).copied(),
            origin_section: true,
        });
    }
    out
}

/// Indices of the rows whose label fuzzy-matches `query`, list order kept.
pub fn visible(rows: &[Row], query: &str) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, r)| palette_match::fuzzy(query, &r.label).is_some())
        .map(|(i, _)| i)
        .collect()
}

/// The trimmed query, when non-empty and equal to no row's name (offer to create it).
pub fn typed_name(rows: &[Row], query: &str) -> Option<String> {
    let q = query.trim();
    (!q.is_empty() && !rows.iter().any(|r| r.target.name() == q)).then(|| q.to_string())
}

pub fn selectable(row: &Row) -> bool {
    row.mark != Mark::Current && row.conflict.unwrap_or(0) == 0
}

/// Uncommitted files that the target branch also changes.
pub fn conflict_count(dirty: &HashSet<PathBuf>, changed: &HashSet<PathBuf>) -> usize {
    dirty.intersection(changed).count()
}

pub fn mark_text(mark: &Mark) -> Option<String> {
    match mark {
        Mark::Current => Some("current".into()),
        Mark::Even => Some("✓".into()),
        Mark::Diverged { ahead, behind } => {
            let mut parts = Vec::new();
            if *ahead > 0 {
                parts.push(format!("↑{ahead}"));
            }
            if *behind > 0 {
                parts.push(format!("↓{behind}"));
            }
            Some(parts.join(" "))
        }
        Mark::LocalOnly => Some("local only".into()),
        Mark::UpstreamGone => Some("upstream gone".into()),
        Mark::None => None,
    }
}

pub fn conflict_text(n: usize) -> String {
    format!("conflict {n} file(s)")
}

pub fn running_line(programs: &[String]) -> Option<String> {
    match programs {
        [] => None,
        [one] => Some(format!("{one} is running in this folder")),
        many => Some(format!(
            "{} programs are running in this folder",
            many.len()
        )),
    }
}

/// The confirmation: the title, then each warning that applies.
pub fn confirm_lines(
    name: &str,
    programs: &[String],
    carried: usize,
    orphans: usize,
) -> Vec<String> {
    let mut lines = vec![format!("Switch to {name}?")];
    lines.extend(running_line(programs));
    if carried > 0 {
        lines.push(format!("{carried} uncommitted file(s) come along"));
    }
    if orphans > 0 {
        lines.push(format!(
            "{orphans} commit(s) on no branch: after switching they are only in the reflog"
        ));
    }
    lines
}

#[cfg(test)]
#[path = "branch_list_tests.rs"]
mod tests;
