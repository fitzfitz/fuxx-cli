//! Whether a page is kept from you for the agent that drives it: from its first step until its turn ends, or it leaves. It
//! is locked while the agent works, on whatever that is, and not while it waits for you.
//! Must not: read a clock, or lock anything (`hold.js` does).

use std::time::{Duration, Instant};

use super::{Driver, Who};

/// An agent nobody tells of counts as at work for this long after its last step.
const UNTOLD: Duration = Duration::from_secs(10);

/// What is told of an agent besides its steps on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    /// It is at work, whatever on: the page, a command, its words.
    Works,
    /// It waits for your answer.
    Asks,
    /// It is done.
    Done,
}

/// What a page is kept for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold<'a> {
    /// Nobody: no cursor is on it either.
    Free,
    /// Nobody, its agent being on another page: as `Free`, but a menu its mouse holds open stays open for it.
    Away,
    /// It is free, the agent's cursor still on it.
    Rests(&'a Who),
    /// A step is being done on it.
    Acts(&'a Who),
    /// The agent works between its steps.
    Works(&'a Who),
}

/// What the one driving does now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Work {
    #[default]
    Acts,
    Works,
    Left,
}

impl Driver {
    /// `who` has the answer to what it did on the page, or looked for. It may be on another page by then.
    pub fn answered(&mut self, who: u64, now: Instant) {
        if let Some((_, last)) = self.driving.as_mut().filter(|(d, _)| d.id == who)
            && self.work != Work::Left
        {
            *last = now;
            self.work = Work::Works;
        }
    }

    /// What `who` is said to do now. A script's terminal is at work, and done, for reasons of its own.
    pub fn does(&mut self, who: u64, doing: Doing) {
        let Some((d, _)) = self.driving.as_mut().filter(|(d, _)| d.id == who) else {
            return;
        };
        if !d.thinks {
            return;
        }
        // Whoever tells this tells when it is over, too.
        d.turns |= doing == Doing::Works;
        self.asks = doing == Doing::Asks;
        if doing == Doing::Done {
            self.driving = None;
            self.taken &= !self.held.is_empty();
        }
    }

    /// `who` went on to another page.
    pub fn leaves(&mut self, who: u64) {
        if self.driving.as_ref().is_some_and(|(d, _)| d.id == who) {
            self.work = Work::Left;
        }
    }

    pub fn hold(&self, now: Instant) -> Hold<'_> {
        let Some((who, _)) = self.driving.as_ref().filter(|_| !self.taken) else {
            return Hold::Free;
        };
        if self.idle_in(now).is_some_and(|left| left.is_zero()) {
            return Hold::Free;
        }
        match self.work {
            Work::Left => Hold::Away,
            _ if !who.thinks || self.asks => Hold::Rests(who),
            Work::Acts => Hold::Acts(who),
            Work::Works if self.works_for(now) == Some(Duration::ZERO) => Hold::Rests(who),
            Work::Works => Hold::Works(who),
        }
    }

    /// How long the one driving still counts as at work, if that ends by itself.
    pub(super) fn works_for(&self, now: Instant) -> Option<Duration> {
        let (who, last) = self.driving.as_ref()?;
        (self.work == Work::Works && !who.turns)
            .then(|| UNTOLD.saturating_sub(now.saturating_duration_since(*last)))
    }
}
