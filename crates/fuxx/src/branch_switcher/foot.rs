//! The popup's foot: what just happened, and what the keys do on the lit row.
//!
//! Must not: draw, or do what a key does.

use std::time::{Duration, Instant};

use fuxx_term::status::age_label;

use super::act::Act;
use super::{BranchSwitcher, Line};

/// What the foot says at its left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Said {
    /// What git is doing, or when it last fetched.
    Quiet(String),
    /// What was just done.
    News(String),
    /// git's refusal, or why nothing happened.
    Refused(String),
}

impl Said {
    /// As a test reads it.
    #[cfg(any(test, feature = "ui-shots"))]
    pub fn words(&self) -> &str {
        let (Said::Quiet(words) | Said::News(words) | Said::Refused(words)) = self;
        words
    }
}

/// What is lit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Lit {
    Nothing,
    Branch(Act),
    /// A name to make; `both`: there are two places it may start.
    New {
        both: bool,
        bad: bool,
    },
    Typed,
    /// The box in a row.
    Renaming,
}

pub(super) fn fetched(at: Instant, now: Instant) -> String {
    let ago = now.saturating_duration_since(at);
    if ago < Duration::from_secs(60) {
        return "Fetched just now".into();
    }
    format!("Fetched {} ago", age_label(ago))
}

/// The keys that work on `lit`, and what each does.
pub(super) fn hints(lit: Lit) -> Vec<(&'static str, &'static str)> {
    let enter = |word| vec![("\u{21b5}", word)];
    let tree = |word| ("\u{2318}\u{21b5}", word);
    let (more, close) = (("\u{2192}", "more"), ("esc", "close"));
    match lit {
        Lit::Branch(Act::Ask) => [enter("switch"), vec![tree("worktree"), more]].concat(),
        Lit::Branch(Act::Way) => {
            [enter("what's in the way"), vec![tree("worktree"), more]].concat()
        }
        Lit::Branch(Act::GoTo(_)) => [enter("go there"), vec![more]].concat(),
        Lit::Branch(Act::OpenWith(_)) => [enter("open"), vec![more]].concat(),
        Lit::Branch(Act::Missing(_) | Act::Making | Act::Wait) => vec![more, close],
        Lit::New { bad: true, .. } => vec![close],
        Lit::New { both, .. } => {
            let from = both.then_some(("\u{21e5}", "start from"));
            let keys = [enter("create"), vec![tree("in a worktree")]].concat();
            from.into_iter().chain(keys).collect()
        }
        Lit::Renaming => [enter("rename"), vec![("esc", "cancel")]].concat(),
        Lit::Typed => [enter("check out"), vec![close]].concat(),
        Lit::Nothing => vec![close],
    }
}

impl BranchSwitcher {
    pub(super) fn said(&self, now: Instant) -> Option<Said> {
        if let Some(busy) = &self.busy {
            return Some(Said::Quiet(busy.clone()));
        }
        if let Some(note) = &self.note {
            return Some(note.clone());
        }
        let when = || self.fetched.map(|at| fetched(at, now));
        self.status().or_else(when).map(Said::Quiet)
    }

    pub(super) fn lit(&self) -> Lit {
        if self.rename.is_some() {
            return Lit::Renaming;
        }
        let line = self.selectable.get(self.selected);
        match line.and_then(|&at| self.lines.get(at)) {
            Some(Line::Row(i)) => Lit::Branch(super::act::act(&self.rows[*i], self.facts.as_ref())),
            Some(Line::New(name)) => Lit::New {
                both: self.stems().len() > 1,
                bad: self.bad_new(name).is_some(),
            },
            Some(Line::Typed(_)) => Lit::Typed,
            Some(Line::Heading(_)) | None => Lit::Nothing,
        }
    }
}

#[cfg(test)]
#[path = "foot_tests.rs"]
mod tests;
