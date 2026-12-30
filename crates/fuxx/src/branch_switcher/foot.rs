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
    /// git's refusal, or why nothing happened.
    Refused(String),
}

/// What is lit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Lit {
    Nothing,
    Branch(Act),
    Typed,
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
    let close = ("esc", "close");
    match lit {
        Lit::Branch(Act::Ask) => enter("switch"),
        Lit::Branch(Act::Way) => enter("what\u{2019}s in the way"),
        Lit::Branch(Act::GoTo(_)) => enter("go there"),
        Lit::Branch(Act::OpenWith(_)) => enter("open"),
        Lit::Typed => [enter("check out"), vec![close]].concat(),
        Lit::Nothing | Lit::Branch(Act::Missing(_) | Act::Wait) => vec![close],
    }
}

impl BranchSwitcher {
    pub(super) fn said(&self, now: Instant) -> Option<Said> {
        if let Some(busy) = &self.busy {
            return Some(Said::Quiet(busy.clone()));
        }
        if let Some(note) = &self.note {
            return Some(Said::Refused(note.clone()));
        }
        let when = || self.fetched.map(|at| fetched(at, now));
        self.status().or_else(when).map(Said::Quiet)
    }

    pub(super) fn lit(&self) -> Lit {
        let line = self.selectable.get(self.selected);
        match line.and_then(|&at| self.lines.get(at)) {
            Some(Line::Row(i)) => Lit::Branch(super::act::act(&self.rows[*i], self.facts.as_ref())),
            Some(Line::Typed(_)) => Lit::Typed,
            Some(Line::Heading(_)) | None => Lit::Nothing,
        }
    }
}

#[cfg(test)]
#[path = "foot_tests.rs"]
mod tests;
