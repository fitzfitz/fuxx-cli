//! Events and waits without any I/O: the lines `events.subscribe` streams, and the pending
//! `session.wait`s with the rules for when each one ends.
//!
//! Pure and GPUI-free (the caller passes the sessions, the time and the screen text), so every
//! rule is unit-tested.

use std::collections::HashMap;
use std::fmt;
use std::time::Instant;

use serde_json::{Value, json};

use crate::scripting::{ApiError, WaitFor, wait_met};
use crate::status::Status;

/// What an event or a wait is about: a terminal (`sN`) or an agent tab (`aN`, M11aa). The two
/// id spaces are apart: `s2` and `a2` are different subjects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Subject {
    Terminal(u64),
    Agent(u64),
}

impl fmt::Display for Subject {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Subject::Terminal(id) => write!(f, "s{id}"),
            Subject::Agent(id) => write!(f, "a{id}"),
        }
    }
}

/// A session (or an agent tab) as an event names it.
pub struct EventSession<'a> {
    pub subject: Subject,
    /// A terminal: its 1-based place in the session list (what `#N` targets). An agent tab:
    /// None (no `#N` targets it), and the event has no `number`.
    pub number: Option<usize>,
    pub name: &'a str,
}

pub enum Event<'a> {
    Opened,
    Closed,
    StatusChanged { from: Status, to: Status },
    TitleChanged { title: Option<&'a str> },
    Renamed { name: &'a str },
    FocusChanged,
    Notification { title: &'a str, body: &'a str },
}

/// One event line's object: `event`, the `session` it's about (if any), its details, and `ts`
/// (unix milliseconds).
pub fn event_json(event: &Event, session: Option<&EventSession>, ts: u64) -> Value {
    let (name, mut line) = match event {
        Event::Opened => ("session.opened", json!({})),
        Event::Closed => ("session.closed", json!({})),
        Event::StatusChanged { from, to } => (
            "status.changed",
            json!({ "from": from.as_str(), "to": to.as_str() }),
        ),
        Event::TitleChanged { title } => ("title.changed", json!({ "title": title })),
        Event::Renamed { name } => ("session.renamed", json!({ "name": name })),
        Event::FocusChanged => ("focus.changed", json!({})),
        Event::Notification { title, body } => {
            ("notification", json!({ "title": title, "body": body }))
        }
    };
    line["event"] = json!(name);
    if let Some(s) = session {
        line["session"] = json!({ "id": s.subject.to_string(), "name": s.name });
        if let Some(number) = s.number {
            line["session"]["number"] = json!(number);
        }
    }
    line["ts"] = json!(ts);
    line
}

/// Which sessions (terminals and agent tabs) a wait watches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Watch {
    One(Subject),
    Any,
}

/// How a wait ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    /// The condition holds for this session.
    Met(Subject),
    /// The watched session closed, and the condition can't hold any more.
    Closed(Subject),
    TimedOut,
}

/// One pending `session.wait`, and the connection its reply goes to.
pub struct Wait<C> {
    pub conn: C,
    /// The request's id, for the reply.
    pub request: Option<u64>,
    pub watch: Watch,
    pub cond: WaitFor,
    /// Each watched session's status when the wait began (for `change`).
    start: Vec<(Subject, Status)>,
    /// Text waits: each watched session's last lines as of the last check (at first, when the
    /// wait began). Only occurrences beyond these count (see `new_occurrences`).
    seen: Vec<(Subject, String)>,
    pub deadline: Option<Instant>,
}

impl<C> Wait<C> {
    /// `sessions`: every open session's (id, status), terminals in sidebar order then agent tabs;
    /// `screen`: a session's last lines (read only for text waits, as their starting point; an
    /// agent tab's is empty, so a text wait on one never holds).
    pub fn new(
        conn: C,
        request: Option<u64>,
        watch: Watch,
        cond: WaitFor,
        sessions: &[(Subject, Status)],
        deadline: Option<Instant>,
        screen: &mut dyn FnMut(Subject) -> String,
    ) -> Self {
        let start: Vec<(Subject, Status)> = sessions
            .iter()
            .filter(|(id, _)| watch == Watch::Any || watch == Watch::One(*id))
            .copied()
            .collect();
        let seen = match cond {
            WaitFor::Text(_) => start.iter().map(|&(id, _)| (id, screen(id))).collect(),
            _ => Vec::new(),
        };
        Self {
            conn,
            request,
            watch,
            cond,
            start,
            seen,
            deadline,
        }
    }

    /// Whether the wait ends now, and how. `sessions`: every open session's (id, status) in
    /// sidebar order; `closed`: sessions closing now (they may still be in `sessions`, for a last
    /// look at their status and screen); `screen`: a session's last lines (read only for text
    /// waits).
    pub fn outcome(
        &mut self,
        now: Instant,
        sessions: &[(Subject, Status)],
        closed: &[Subject],
        screen: &mut dyn FnMut(Subject) -> String,
    ) -> Option<Outcome> {
        let ended = self.met(sessions, closed, screen);
        if ended.is_some() {
            return ended;
        }
        self.deadline
            .is_some_and(|d| now >= d)
            .then_some(Outcome::TimedOut)
    }

    /// The condition's outcome, deadline aside.
    fn met(
        &mut self,
        sessions: &[(Subject, Status)],
        closed: &[Subject],
        screen: &mut dyn FnMut(Subject) -> String,
    ) -> Option<Outcome> {
        let exit_counts = matches!(self.cond, WaitFor::Exit | WaitFor::Change);
        match self.watch {
            Watch::One(id) => {
                let open = sessions.iter().find(|(s, _)| *s == id);
                if let Some(&(_, now)) = open
                    && self.holds(id, now, screen)
                {
                    return Some(Outcome::Met(id));
                }
                if closed.contains(&id) {
                    return Some(if exit_counts {
                        Outcome::Met(id)
                    } else {
                        Outcome::Closed(id)
                    });
                }
                open.is_none().then_some(Outcome::Closed(id))
            }
            Watch::Any => {
                if exit_counts && let Some(&id) = closed.first() {
                    return Some(Outcome::Met(id));
                }
                sessions
                    .iter()
                    .find(|&&(id, now)| self.holds(id, now, screen))
                    .map(|&(id, _)| Outcome::Met(id))
            }
        }
    }

    /// Whether the condition holds for an open session. One opened after the wait began starts
    /// from idle (every session and agent tab opens idle, and ids are never reused) and from a
    /// blank screen.
    /// A text wait holds when the text appears anew since the last check.
    fn holds(
        &mut self,
        id: Subject,
        now: Status,
        screen: &mut dyn FnMut(Subject) -> String,
    ) -> bool {
        if let WaitFor::Text(text) = &self.cond {
            let lines = screen(id);
            let slot = self.seen.iter().position(|(s, _)| *s == id);
            let before = slot.map_or("", |i| self.seen[i].1.as_str());
            let met = new_occurrences(before, &lines, text) > 0;
            match slot {
                Some(i) => self.seen[i].1 = lines,
                None => self.seen.push((id, lines)),
            }
            return met;
        }
        let start = self
            .start
            .iter()
            .find(|(s, _)| *s == id)
            .map_or(Status::Idle, |&(_, start)| start);
        wait_met(&self.cond, start, now, "", false)
    }
}

/// How many more times `text` is in `now` than in what is left of `before` (both a session's
/// last lines, oldest first). Output scrolls `before`'s first lines away, so `now` is lined up
/// where `before`'s lines match its first lines for longest (the fewest scrolled away on a tie);
/// the lines above that are gone and their occurrences don't count as still there. Nothing
/// lining up (a cleared screen, or a whole window of new output) makes all of `now` new.
fn new_occurrences(before: &str, now: &str, text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = now.lines().collect();
    let mut gone = old.len();
    let mut longest = 0;
    for start in 0..old.len() {
        let matching = old[start..]
            .iter()
            .zip(&new)
            .take_while(|(a, b)| a == b)
            .count();
        if matching > longest {
            (gone, longest) = (start, matching);
        }
    }
    let kept = old[gone..].join("\n");
    now.matches(text)
        .count()
        .saturating_sub(kept.matches(text).count())
}

/// The reply a finished wait sends.
pub fn wait_reply(outcome: Outcome) -> Result<Value, ApiError> {
    match outcome {
        Outcome::Met(id) => Ok(json!({ "id": id.to_string() })),
        Outcome::Closed(id) => Err(ApiError::not_found(format!(
            "{id} closed before the wait was met"
        ))),
        Outcome::TimedOut => Err(ApiError::timeout("timed out waiting")),
    }
}

/// Every pending wait.
pub struct WaitTable<C> {
    waits: Vec<Wait<C>>,
}

impl<C> Default for WaitTable<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C> WaitTable<C> {
    pub fn new() -> Self {
        Self { waits: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.waits.is_empty()
    }

    pub fn push(&mut self, wait: Wait<C>) {
        self.waits.push(wait);
    }

    /// One pass over every wait: those whose client `is_gone` are dropped unanswered, and those
    /// that ended are taken out with their outcome. Each session's screen is read at most once.
    pub fn check(
        &mut self,
        now: Instant,
        sessions: &[(Subject, Status)],
        closed: &[Subject],
        mut screen: impl FnMut(Subject) -> String,
        is_gone: impl Fn(&C) -> bool,
    ) -> Vec<(Wait<C>, Outcome)> {
        let mut seen: HashMap<Subject, String> = HashMap::new();
        let mut cached = |id: Subject| seen.entry(id).or_insert_with(|| screen(id)).clone();
        let mut finished = Vec::new();
        let mut i = 0;
        while i < self.waits.len() {
            if is_gone(&self.waits[i].conn) {
                self.waits.remove(i);
            } else if let Some(outcome) = self.waits[i].outcome(now, sessions, closed, &mut cached)
            {
                finished.push((self.waits.remove(i), outcome));
            } else {
                i += 1;
            }
        }
        finished
    }
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
