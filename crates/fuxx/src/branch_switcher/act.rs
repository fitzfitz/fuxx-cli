//! What a row of the popup says at its right and what Enter does on it, from the branch and from who works where. Pure.
//!
//! Must not: draw, or ask git or the disk.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use fuxx_agent::providers::by_name;
use fuxx_git::branch_list::{Mark as Behind, Row};
use fuxx_git::worktrees::{Base, Lock};
use fuxx_term::status::Status;
use fuxx_workspace::model::TabId;

use crate::worktrees::{Held, Look, Seat};

/// Who is in the worktree a branch is checked out in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum There {
    /// A tab, by its seat: the one that needs you most.
    Here(usize),
    Free,
    /// A program that is no tab's.
    Outside,
    /// Its folder is gone from the disk.
    Missing,
    /// It is still being made.
    Making,
    /// No folder of the project (a bare repository's own): git has the last word on a switch.
    Nowhere,
}

/// What the pass after the first read found.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Facts {
    /// Each worktree a branch is checked out in.
    pub at: HashMap<PathBuf, There>,
    pub base: Option<Base>,
    /// The branches `base` has all of.
    pub merged: HashSet<String>,
    /// The branches in the middle of a rebase or a bisect; none: nobody can tell.
    pub held: Option<HashSet<String>>,
}

/// A row's one mark, the first that applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    /// The agent, as it is called, and what it does.
    Who(String, Status),
    Terminal,
    Outside,
    Worktree,
    Missing,
    InWay(usize),
    Track {
        up: u32,
        down: u32,
    },
    /// The default branch has all of it: that one's name.
    InMain(String),
    LocalOnly,
    Gone,
}

impl Mark {
    /// `narrow`: as short as it can be told.
    pub(super) fn words(&self, narrow: bool) -> String {
        match self {
            Mark::Who(who, _) if narrow => who.clone(),
            Mark::Who(who, Status::Working) => format!("{who} working"),
            Mark::Who(who, Status::Waiting) => format!("{who} waits for you"),
            Mark::Who(who, Status::Done) => format!("{who} done"),
            Mark::Who(who, Status::Idle) => format!("{who} idle"),
            Mark::Terminal => "Terminal open".into(),
            Mark::Outside => "In use outside fuxx".into(),
            Mark::Worktree => "Worktree".into(),
            Mark::Missing => "worktree folder missing".into(),
            Mark::InWay(n) if narrow => format!("{n} in the way"),
            Mark::InWay(n) => format!("{} in the way", files(*n)),
            Mark::Track { up, down } => {
                let part = |arrow: char, n: u32| (n > 0).then(|| format!("{arrow}{n}"));
                let both = [part('\u{2191}', *up), part('\u{2193}', *down)];
                both.into_iter().flatten().collect::<Vec<_>>().join(" ")
            }
            Mark::InMain(main) => format!("in {main}"),
            Mark::LocalOnly => "local only".into(),
            Mark::Gone => "gone from origin".into(),
        }
    }
}

/// `1 file`, `3 files`.
pub(super) fn files(n: usize) -> String {
    format!("{n} file{}", if n == 1 { "" } else { "s" })
}

/// What an agent is called.
pub(super) fn called(agent: &str) -> String {
    by_name(agent).map_or(agent, |p| p.info().who.1).to_string()
}

/// The worktree `row`'s branch is checked out in, and who is there, if that is known.
fn worktree<'a>(
    row: &'a Row,
    facts: Option<&'a Facts>,
) -> Option<(&'a PathBuf, Option<&'a There>)> {
    let at = row.worktree.as_ref()?;
    let there = facts.and_then(|f| f.at.get(at));
    (there != Some(&There::Nowhere)).then_some((at, there))
}

/// `row`'s mark; `facts`: none before the pass. Even with origin says nothing.
pub(super) fn mark(row: &Row, facts: Option<&Facts>, seats: &[Seat]) -> Option<Mark> {
    if let Some((_, there)) = worktree(row, facts) {
        return Some(match there {
            Some(There::Here(n)) => match seats.get(*n).map(|s| (s.agent, s.status)) {
                Some((Some(agent), status)) => Mark::Who(called(agent), status),
                Some((None, _)) => Mark::Terminal,
                None => Mark::Worktree,
            },
            Some(There::Outside) => Mark::Outside,
            Some(There::Missing) => Mark::Missing,
            Some(There::Free | There::Making | There::Nowhere) | None => Mark::Worktree,
        });
    }
    if let Some(n) = row.conflict.filter(|&n| n > 0) {
        return Some(Mark::InWay(n));
    }
    if let Behind::Diverged { ahead, behind } = row.mark {
        return Some(Mark::Track {
            up: ahead,
            down: behind,
        });
    }
    let base = facts.and_then(|f| Some((f.base.as_ref()?, &f.merged)));
    let in_main = base.filter(|(base, merged)| {
        let name = row.target.name();
        !row.origin_section && base.name != name && merged.contains(name)
    });
    if let Some((base, _)) = in_main {
        return Some(Mark::InMain(base.name.clone()));
    }
    match row.mark {
        Behind::LocalOnly => Some(Mark::LocalOnly),
        Behind::UpstreamGone => Some(Mark::Gone),
        _ => None,
    }
}

/// What Enter does on a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// The question before a switch.
    Ask,
    /// The files in the way.
    Way,
    /// To the tab of this seat.
    GoTo(usize),
    /// An agent or a terminal in its worktree.
    OpenWith(PathBuf),
    /// Nothing: its worktree's folder isn't on this disk.
    Missing(PathBuf),
    /// Nothing yet: who is in its worktree isn't known.
    Wait,
    /// Nothing yet: its worktree is still being made.
    Making,
}

pub(super) fn act(row: &Row, facts: Option<&Facts>) -> Act {
    let Some((at, there)) = worktree(row, facts) else {
        return match row.conflict {
            Some(n) if n > 0 => Act::Way,
            _ => Act::Ask,
        };
    };
    match there {
        Some(There::Here(n)) => Act::GoTo(*n),
        Some(There::Free | There::Outside) => Act::OpenWith(at.clone()),
        Some(There::Missing) => Act::Missing(at.clone()),
        Some(There::Making) => Act::Making,
        Some(There::Nowhere) | None => Act::Wait,
    }
}

/// Who is in each worktree `branches` are checked out in. `live`: `look.seats` as they are now (none: closed since);
/// `gone`: the folders that aren't on the disk; `making`: those being made. No look: nobody known of.
pub(super) fn there<'a>(
    branches: impl Iterator<Item = &'a PathBuf>,
    look: Option<&Look>,
    live: &[Option<Seat>],
    gone: &HashSet<PathBuf>,
    making: &HashSet<PathBuf>,
) -> HashMap<PathBuf, There> {
    let one = |at: &PathBuf| {
        if gone.contains(at) {
            return There::Missing;
        }
        let Some(look) = look else {
            return There::Free;
        };
        if making.contains(at) {
            return There::Making;
        }
        let Some(i) = look.listed.iter().position(|l| l.path == *at) else {
            return There::Nowhere;
        };
        let place = &look.places[i];
        match place.seats(live).first() {
            Some(&n) => There::Here(n),
            None if place.lock == Lock::Live => There::Outside,
            None => There::Free,
        }
    };
    branches.map(|at| (at.clone(), one(at))).collect()
}

/// What runs in the folder `at` itself, and not in a worktree inside it: its terminals' `programs` (as they are called)
/// and the agents at work there, a terminal's agent once. `live`: `look.seats` as they are now.
pub(super) fn runs_here(
    at: &Path,
    look: &Look,
    live: &[Option<Seat>],
    programs: &[(TabId, String)],
) -> Vec<String> {
    let place = look.listed.iter().position(|l| l.path == at);
    let Some(Held::Fuxx(seats)) = place.map(|i| &look.places[i].held) else {
        return Vec::new();
    };
    let said = |seat: &Seat| {
        let mut own = programs.iter().filter(|_| seat.window.is_none());
        let program = own.find(|(tab, _)| *tab == seat.tab);
        let at_work = matches!(seat.status, Status::Working | Status::Waiting);
        match (seat.agent, program) {
            (Some(agent), Some(_)) => Some(called(agent)),
            (Some(agent), None) => at_work.then(|| called(agent)),
            (None, program) => program.map(|(_, label)| label.clone()),
        }
    };
    seats
        .iter()
        .filter_map(|&n| said(live.get(n)?.as_ref()?))
        .collect()
}

#[cfg(test)]
#[path = "act_tests.rs"]
mod tests;
