//! Whether a page is kept from you for the agent that drives it: by what the agent does between its steps, and for how long
//! that counts. Must not: read a clock, or lock anything (`hold.js` does).

use std::time::{Duration, Instant};

use super::{Driver, Who};

/// An agent that isn't told its turn ended thinks about the page until this long after its last step: nobody tells what else
/// it does.
const UNTOLD: Duration = Duration::from_secs(10);
/// Words that go on for this long are an answer, and not a line between two steps.
const WRITES: Duration = Duration::from_millis(1500);

/// What an agent does that isn't a step on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    /// A tool that isn't the browser's: a command, a file.
    Elsewhere,
    /// Words to you.
    Writes,
    /// Those words are over.
    Wrote,
    /// It waits for your answer.
    Asks,
}

/// What a page is kept for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold<'a> {
    /// Nobody: no cursor is on it either.
    Free,
    /// Nobody, while the agent works elsewhere: as `Free`, but a menu its mouse holds open stays open for it.
    Away,
    /// It is free, the agent's cursor still where it was.
    Rests,
    /// A step is being done on it.
    Acts(&'a Who),
    /// The agent takes in what its step gave.
    Thinks(&'a Who),
}

/// What the one driving does now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Work {
    #[default]
    Acts,
    Thinks,
    /// It began to write then.
    Writes(Instant),
    Asks,
    Left,
}

impl Driver {
    /// `who` has the answer to what it did on the page, or looked for.
    pub fn answered(&mut self, who: u64, now: Instant) {
        if let Some((_, last)) = self.driving.as_mut().filter(|(d, _)| d.id == who) {
            *last = now;
            self.work = Work::Thinks;
        }
    }

    /// `who` does something else than a step on the page.
    pub fn does(&mut self, who: u64, doing: Doing, now: Instant) {
        if self.driving.as_ref().is_none_or(|(d, _)| d.id != who) {
            return;
        }
        self.work = match (doing, self.work) {
            (Doing::Elsewhere, _) => Work::Left,
            (Doing::Writes, Work::Thinks) => Work::Writes(now),
            // A line between two steps: it thinks on, however long its next one takes to come.
            (Doing::Wrote, Work::Writes(since))
                if now.saturating_duration_since(since) < WRITES =>
            {
                Work::Thinks
            }
            (Doing::Asks, Work::Acts | Work::Thinks | Work::Writes(_)) => Work::Asks,
            (_, same) => same,
        };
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
            _ if !who.thinks => Hold::Rests,
            Work::Acts => Hold::Acts(who),
            Work::Asks => Hold::Rests,
            Work::Thinks | Work::Writes(_) => match self.thinks_for(now) {
                Some(Duration::ZERO) => Hold::Rests,
                _ => Hold::Thinks(who),
            },
        }
    }

    /// How long the one driving still counts as thinking, if that ends by itself.
    pub(super) fn thinks_for(&self, now: Instant) -> Option<Duration> {
        let (who, last) = self.driving.as_ref()?;
        let left = |from: Instant, limit: Duration| {
            limit.saturating_sub(now.saturating_duration_since(from))
        };
        match self.work {
            Work::Writes(since) => Some(left(since, WRITES)),
            Work::Thinks if !who.turns => Some(left(*last, UNTOLD)),
            _ => None,
        }
    }
}
