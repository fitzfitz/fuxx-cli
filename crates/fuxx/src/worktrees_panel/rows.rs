//! What the panel's rows say, from the last pass over the project: the two sections, each folder's name, who is there, its
//! state and what it holds. Pure.
//!
//! Must not: draw, ask git, or decide by itself what may be deleted (`fuxx_git::worktrees::judge`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use fuxx_agent::providers::by_name;
use fuxx_base::temp_files::model::size_label;
use fuxx_git::status::{Change, Counts};
use fuxx_git::sync::ago_label;
use fuxx_git::worktrees::{Base, Facts, Holds, Listed, Lock, Verdict, inside, judge};
use fuxx_term::status::{Status, age_label, urgency};

use crate::worktrees::{Held, Look, Placement, Seat};

/// Nothing there yet: it is being read, or git gave no answer.
const READING: &str = "\u{2026}";

/// The last pass over a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Known {
    /// The project, by the folder git can always be asked in (`Listing::home`).
    pub home: PathBuf,
    pub listed: Vec<Listed>,
    pub base: Option<Base>,
    pub seats: Vec<Seat>,
    /// Each of `listed`'s.
    pub places: Vec<Placement>,
    /// What each holds, by its path: none there, not read yet; none inside, git gave no answer.
    pub holds: HashMap<PathBuf, Option<Holds>>,
}

impl From<Look> for Known {
    fn from(look: Look) -> Self {
        Self {
            home: look.home,
            listed: look.listed,
            base: look.base,
            seats: look.seats,
            places: look.places,
            holds: HashMap::new(),
        }
    }
}

/// What the rows are made of.
pub(crate) struct Seen<'a> {
    pub known: &'a Known,
    /// `known.seats` as they are now; none: closed since.
    pub live: &'a [Option<Seat>],
    pub sizes: &'a HashMap<PathBuf, u64>,
    pub deleting: &'a HashSet<PathBuf>,
    pub now: Instant,
    pub wall: SystemTime,
}

/// In use, or not in use.
#[derive(Debug, PartialEq)]
pub(crate) struct Section {
    pub used: bool,
    pub rows: Vec<Row>,
}

/// Who is there, as its tile draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tile {
    /// An agent, by its provider's name.
    Agent(&'static str, Status),
    Terminal(Status),
    /// Somebody fuxx doesn't know.
    Outside,
    Free,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum State {
    /// With its age.
    Working(String),
    Waiting,
    /// With its age.
    Done(String),
    Idle,
    Terminal,
    Outside,
    NothingToLose,
    /// When it last changed; none: not known.
    Touched(Option<String>),
    Deleting,
}

impl State {
    pub(crate) fn words(&self) -> String {
        match self {
            State::Working(age) => format!("Working {age}"),
            State::Waiting => "Waits for you".into(),
            State::Done(age) => format!("Done {age} ago"),
            State::Idle => "Idle".into(),
            State::Terminal => "Terminal open".into(),
            State::Outside => "In use outside fuxx".into(),
            State::NothingToLose => "Nothing to lose".into(),
            State::Touched(ago) => ago.clone().unwrap_or_default(),
            State::Deleting => "Deleting\u{2026}".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub path: PathBuf,
    /// Its branch, else its short commit.
    pub name: String,
    pub main: bool,
    pub tile: Tile,
    pub state: State,
    /// `7 files · 4 commits`, or its size when it holds neither.
    pub facts: String,
    pub added: u64,
    pub removed: u64,
    pub verdict: Verdict,
    /// Its tabs (places in `Known::seats`), the one that speaks for it first.
    pub seats: Vec<usize>,
    /// Somebody is there now: a tab that isn't only done with its work there (`Placement::busy`), or a stranger.
    pub busy: bool,
    /// Not busy, but an agent worked there: who and when, for the question.
    pub last: Option<String>,
    pub deleting: bool,
}

impl Row {
    /// Whether Delete… is offered: nobody there now, not the project itself, not on its way out.
    pub(super) fn may_be_asked(&self) -> bool {
        !self.busy && !self.main && !self.deleting
    }
}

/// The sections, In use first; one with no row is left out. git's own order inside, the main folder first.
pub(crate) fn sections(seen: &Seen) -> Vec<Section> {
    let known = seen.known;
    let rows = known.listed.iter().zip(&known.places);
    let (used, free): (Vec<_>, Vec<_>) = rows
        .map(|(at, place)| row(at, place, seen))
        .partition(|(used, _)| *used);
    [(true, used), (false, free)]
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(used, rows)| Section {
            used,
            rows: rows.into_iter().map(|(_, row)| row).collect(),
        })
        .collect()
}

/// `at`'s row, and whether it is in use.
fn row(at: &Listed, place: &Placement, seen: &Seen) -> (bool, Row) {
    let known = seen.known;
    let seat = |n: &usize| seen.live.get(*n).and_then(Option::as_ref);
    let mut seats: Vec<usize> = match &place.held {
        Held::Fuxx(seats) => seats.clone(),
        Held::Free | Held::Outside => Vec::new(),
    };
    seats.retain(|n| seat(n).is_some());
    // An agent speaks before a terminal, the more urgent before the less.
    seats.sort_by_key(|n| {
        let rank = seat(n).map(|s| (s.agent.is_some(), urgency(s.status)));
        std::cmp::Reverse(rank)
    });
    let lead = seats.first().and_then(seat);
    let outside = lead.is_none() && place.lock == Lock::Live;
    let used = place.busy(|n| seat(&n).map(|s| s.status));
    let last = lead.filter(|_| !used).and_then(|s| last(s, seen.now));
    let read = known.holds.get(&at.path);
    let holds = read.and_then(Option::as_ref);
    let verdict = judge(&Facts {
        at,
        holds,
        base: known.base.as_ref(),
        used,
        lock: place.lock.clone(),
        shared: known
            .listed
            .iter()
            .any(|l| l.path != at.path && l.branch.is_some() && l.branch == at.branch),
        inside: inside(&at.path, &known.home, &known.listed),
    });
    let deleting = seen.deleting.contains(&at.path);
    let tile = match lead {
        Some(s) => s
            .agent
            .map_or(Tile::Terminal(s.status), |a| Tile::Agent(a, s.status)),
        None if outside => Tile::Outside,
        None => Tile::Free,
    };
    let state = match lead {
        _ if deleting => State::Deleting,
        Some(s) => told(s, seen.now),
        None if outside => State::Outside,
        None if verdict.nothing_to_lose() => State::NothingToLose,
        None => State::Touched(
            holds
                .and_then(|h| h.touched)
                .map(|t| ago_label(t, seen.wall)),
        ),
    };
    let (added, removed) = holds.map_or((0, 0), lines);
    let row = Row {
        path: at.path.clone(),
        name: name(at),
        main: at.main,
        tile,
        state,
        facts: facts(holds, seen.sizes.get(&at.path).copied()),
        added,
        removed,
        verdict,
        seats,
        busy: used || outside,
        last,
        deleting,
    };
    (lead.is_some() || outside, row)
}

/// A worktree's branch, else its short commit.
pub(crate) fn name(at: &Listed) -> String {
    at.branch
        .clone()
        .unwrap_or_else(|| at.head.chars().take(7).collect())
}

fn told(seat: &Seat, now: Instant) -> State {
    let age = || {
        let since = seat.since.unwrap_or(now);
        age_label(now.saturating_duration_since(since))
    };
    match seat.status {
        _ if seat.agent.is_none() => State::Terminal,
        Status::Working => State::Working(age()),
        Status::Waiting => State::Waiting,
        Status::Done => State::Done(age()),
        Status::Idle => State::Idle,
    }
}

/// Who worked there last, and how long ago when it said it was done.
fn last(seat: &Seat, now: Instant) -> Option<String> {
    let who = by_name(seat.agent?)?.info().label;
    let done = seat.since.filter(|_| seat.status == Status::Done);
    let ago = done.map(|t| format!(", {} ago", age_label(now.saturating_duration_since(t))));
    Some(format!(
        "{who} worked here last{}.",
        ago.unwrap_or_default()
    ))
}

/// `1 file`, `7 files`.
pub(crate) fn count(n: usize, one: &str) -> String {
    let s = if n == 1 { "" } else { "s" };
    format!("{n} {one}{s}")
}

fn facts(holds: Option<&Holds>, size: Option<u64>) -> String {
    let Some(holds) = holds else {
        return READING.into();
    };
    let files = Some(holds.files()).filter(|&n| n > 0);
    let commits = holds.ahead.filter(|&n| n > 0);
    let said: Vec<String> = files
        .map(|n| count(n, "file"))
        .into_iter()
        .chain(commits.map(|n| count(n as usize, "commit")))
        .collect();
    if said.is_empty() {
        size.map(size_label).unwrap_or_default()
    } else {
        said.join(" \u{b7} ")
    }
}

/// The lines added and removed in the files not committed.
fn lines(holds: &Holds) -> (u64, u64) {
    let each = holds.changes.entries.iter().map(|c| c.counts);
    each.fold((0, 0), |(a, r), counts| match counts {
        Counts::Lines { added, removed } => (a + u64::from(added), r + u64::from(removed)),
        Counts::Binary | Counts::Unknown => (a, r),
    })
}

/// The files not committed, one line each: a file staged and edited again has its counts together.
pub(crate) fn files(holds: &Holds) -> Vec<Change> {
    let mut out: Vec<Change> = Vec::new();
    let mut at: HashMap<&Path, usize> = HashMap::new();
    for change in &holds.changes.entries {
        match at.get(change.path.as_path()) {
            Some(&i) => out[i].counts = both(out[i].counts, change.counts),
            None => {
                at.insert(&change.path, out.len());
                out.push(change.clone());
            }
        }
    }
    out
}

fn both(a: Counts, b: Counts) -> Counts {
    match (a, b) {
        (
            Counts::Lines { added, removed },
            Counts::Lines {
                added: a2,
                removed: r2,
            },
        ) => Counts::Lines {
            added: added + a2,
            removed: removed + r2,
        },
        (Counts::Unknown, known) | (known, _) => known,
    }
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
