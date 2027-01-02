//! Who uses a page (Browser 2): the agent that acts on it, and you, who can take it over or simply type in it. An agent's
//! step asks first (`may`) and is held while the page is yours; `shows` is what the strip over the page says, and
//! `holding` whether the page is kept from you meanwhile.
//! Must not: wait (whoever asks does), read a clock, or know how anything is drawn.

use std::collections::HashMap;
use std::time::{Duration, Instant};

mod holding;

use holding::Work;
pub use holding::{Doing, Hold};

/// An agent, as a page knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Who {
    /// Its tab.
    pub id: u64,
    pub name: String,
    /// Whether it is told when it stops working: an agent tab's is, and a terminal's whose status follows it (`Doing`).
    pub turns: bool,
    /// Whether it works on between its steps: a script doesn't.
    pub thinks: bool,
}

/// Whether a step may be done now; else how long until it asks again, or why it isn't done at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum May {
    Go,
    Wait(Duration),
    No(&'static str),
}

/// What the strip says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows<'a> {
    Using(&'a Who),
    /// It works between its steps, on whatever that is.
    Working(&'a Who),
    /// You have taken the page over; `waits`: a step of `who`'s is held.
    Yours {
        who: &'a Who,
        waits: bool,
    },
    /// A step of its is held while you type.
    Typing(&'a Who),
}

/// Typing is over this long after the last key, and holds a step no longer than `TYPING_LIMIT`.
const TYPED: Duration = Duration::from_millis(1500);
const TYPING_LIMIT: Duration = Duration::from_secs(20);
/// How long a step waits for a page that was taken over.
const TAKEN_LIMIT: Duration = Duration::from_secs(300);
/// An agent that isn't told it stopped uses the page until this long after its last step.
const IDLE: Duration = Duration::from_secs(30);
/// The longest until a held step asks again, and how long after its last asking it still counts as held: a busy page takes a
/// second to say when it was typed in.
const LOOK: Duration = Duration::from_millis(250);
const HELD: Duration = Duration::from_secs(2);

const IS_TAKEN: &str = "the person has taken this page over and hasn't given it back: nothing was done \
                        (ask them, or go on with something else)";
const IS_TYPING: &str = "the person is typing in the page: nothing was done (try again in a while)";
const IS_OVER: &str = "the turn this was for is over: nothing was done";

/// A step that was told to wait.
#[derive(Clone, Debug)]
struct Held {
    who: Who,
    typing: bool,
    asked_last: Instant,
}

#[derive(Clone, Debug, Default)]
pub struct Driver {
    /// Whose step was the last, and when it was, or its answer.
    driving: Option<(Who, Instant)>,
    work: Work,
    /// It waits for your answer, whatever else it does.
    asks: bool,
    /// Whose cursor was where last, in the window of the page.
    cursor: Option<(u64, (i32, i32))>,
    taken: bool,
    /// When it was last given back.
    given: Option<Instant>,
    held: Vec<Held>,
    /// When each one's last turn ended: a step from before it isn't done any more.
    ended: HashMap<u64, Instant>,
}

impl Driver {
    /// `who` acts on the page now.
    pub fn step(&mut self, who: Who, now: Instant) {
        self.free(who.id);
        if self.driving.as_ref().is_none_or(|(d, _)| d.id != who.id) {
            self.asks = false;
        }
        self.driving = Some((who, now));
        self.work = Work::Acts;
    }

    /// The cursor of the one driving went to `at`.
    pub fn cursor_at(&mut self, at: (i32, i32)) {
        self.cursor = self.driving.as_ref().map(|(who, _)| (who.id, at));
    }

    /// Where the cursor of the one driving was, on this page or the one before.
    pub fn cursor(&self) -> Option<(i32, i32)> {
        let (who, _) = self.driving.as_ref()?;
        self.cursor
            .filter(|(id, _)| *id == who.id)
            .map(|(_, at)| at)
    }

    /// Whether the step `who` asked to do at `asked` may be done; `typed` is when you last typed in the page.
    pub fn may(&mut self, who: &Who, asked: Instant, typed: Option<Instant>, now: Instant) -> May {
        let since = |at: Instant| now.saturating_duration_since(at);
        self.nobody_s(now);
        self.free(who.id);
        if self.ended.get(&who.id).is_some_and(|at| *at >= asked) {
            return May::No(IS_OVER);
        }
        let (typing, left) = if self.taken {
            (false, TAKEN_LIMIT.saturating_sub(since(asked)))
        } else {
            let quiet = typed.map_or(Duration::ZERO, |at| TYPED.saturating_sub(since(at)));
            if quiet.is_zero() {
                return May::Go;
            }
            let from = self.given.map_or(asked, |given| given.max(asked));
            (true, quiet.min(TYPING_LIMIT.saturating_sub(since(from))))
        };
        if left.is_zero() {
            return May::No(if typing { IS_TYPING } else { IS_TAKEN });
        }
        self.held.push(Held {
            who: who.clone(),
            typing,
            asked_last: now,
        });
        May::Wait(left.min(LOOK))
    }

    /// Whether the step `who` asked to do at `asked`, and was let do (`may`), may still be done now, its cursor there: else why
    /// it isn't done.
    pub fn still(
        &mut self,
        who: &Who,
        asked: Instant,
        typed: Option<Instant>,
        now: Instant,
    ) -> Result<(), &'static str> {
        let may = self.may(who, asked, typed, now);
        self.free(who.id);
        match may {
            May::Go => Ok(()),
            May::No(why) => Err(why),
            May::Wait(_) if self.taken => Err(IS_TAKEN),
            May::Wait(_) => Err(IS_TYPING),
        }
    }

    /// The page is yours until you give it back.
    pub fn take(&mut self) {
        self.taken = true;
    }

    pub fn give(&mut self, now: Instant) {
        self.taken = false;
        self.given = Some(now);
    }

    /// `who`'s turn is over, or its tab is gone: nothing it asked for before is done any more. A page taken over from the
    /// only one there is free again.
    pub fn ended(&mut self, who: u64, now: Instant) {
        self.ended.retain(|_, at| now - *at < TAKEN_LIMIT);
        self.ended.insert(who, now);
        self.free(who);
        if self.driving.as_ref().is_some_and(|(d, _)| d.id == who) {
            self.driving = None;
        }
        self.nobody_s(now);
    }

    /// A page nobody uses or waits for isn't taken from anyone: there is no strip to give it back with.
    fn nobody_s(&mut self, now: Instant) {
        if self.driving.is_none() && self.holds(now).next().is_none() {
            self.taken = false;
        }
    }

    pub fn shows(&self, now: Instant) -> Option<Shows<'_>> {
        let held = self.holds(now).last();
        let driving = self.driving.as_ref().map(|(who, _)| who);
        if self.taken {
            let who = held.map(|h| &h.who).or(driving)?;
            let waits = held.is_some();
            return Some(Shows::Yours { who, waits });
        }
        if let Some(held) = held.filter(|h| h.typing) {
            return Some(Shows::Typing(&held.who));
        }
        match self.hold(now) {
            Hold::Away => return None,
            Hold::Works(who) => return Some(Shows::Working(who)),
            _ => {}
        }
        let idle = self.idle_in(now);
        driving
            .filter(|_| idle.is_none_or(|left| !left.is_zero()))
            .map(Shows::Using)
    }

    /// How long until it shows something else, or holds the page for something else, without anything being done; none: never.
    pub fn next(&self, now: Instant) -> Option<Duration> {
        let held = self.holds(now).map(|h| HELD - (now - h.asked_last)).min();
        let idle = self.idle_in(now).filter(|left| !left.is_zero());
        let works = self.works_for(now).filter(|left| !left.is_zero());
        held.into_iter().chain(idle).chain(works).min()
    }

    /// How long the one driving still counts as doing so, if that ends by itself.
    fn idle_in(&self, now: Instant) -> Option<Duration> {
        let (who, last) = self.driving.as_ref()?;
        (!who.turns && !self.taken).then(|| IDLE.saturating_sub(now - *last))
    }

    /// The steps held now. One whose caller went away has stopped asking.
    fn holds(&self, now: Instant) -> impl Iterator<Item = &Held> {
        self.held
            .iter()
            .filter(move |h| now.saturating_duration_since(h.asked_last) < HELD)
    }

    fn free(&mut self, who: u64) {
        self.held.retain(|h| h.who.id != who);
    }
}

#[cfg(test)]
#[path = "driver_tests.rs"]
mod tests;
