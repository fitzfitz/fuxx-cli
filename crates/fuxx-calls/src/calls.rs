//! Who may ask whom, and which ask goes next (the design's safety rules 3 to 6). An ask waits in line for its tab,
//! runs as that tab's turn, and ends once: answered, turned down, withdrawn, or its tab gone. Must not: send anything,
//! or read a clock; the app says when a wait ran out.

use std::collections::HashMap;
use std::hash::Hash;

/// How many asks a caller's turn may make.
pub const MAX_ASKS: u8 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AskId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// In line for its tab.
    Queued,
    /// Given to its tab, whose turn hasn't begun (it may be waking up).
    Given,
    /// Its tab's turn.
    Running,
}

#[derive(Clone, Debug)]
pub struct Ask<T> {
    pub id: AskId,
    pub caller: T,
    pub target: T,
    pub message: String,
    state: State,
    /// The caller still waits for the answer.
    waited: bool,
}

/// Why an ask isn't made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal<T> {
    Yourself,
    /// The caller's own turn is an answer to `caller` (no chains).
    Answering {
        caller: T,
    },
    /// `tab` waits on the caller: itself (`direct`), or through other tabs.
    Circle {
        tab: T,
        direct: bool,
    },
    TooMany,
}

/// An ask that ended with its tab: who asked, and whether they still wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished<T> {
    pub id: AskId,
    pub caller: T,
    pub waited: bool,
}

/// Where an ask was when its wait ran out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiting {
    InQueue,
    Running,
}

/// What a stopped caller had asked, each with its tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Withdrawn<T> {
    pub queued: Vec<(AskId, T)>,
    /// Their turns are to be stopped.
    pub running: Vec<(AskId, T)>,
}

/// What a closed tab leaves behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Closed<T> {
    /// The asks made of it.
    pub asked: Vec<Finished<T>>,
    /// The asks it made.
    pub withdrawn: Withdrawn<T>,
}

#[derive(Debug)]
pub struct Calls<T> {
    /// Those not ended, oldest first: a handful at most, so a scan is the fastest look-up.
    asks: Vec<Ask<T>>,
    /// How many each caller made in its turn.
    made: HashMap<T, u8>,
    last: u64,
}

impl<T> Default for Calls<T> {
    fn default() -> Self {
        Self {
            asks: Vec::new(),
            made: HashMap::new(),
            last: 0,
        }
    }
}

impl<T: Copy + Eq + Hash> Calls<T> {
    pub fn ask(&mut self, caller: T, target: T, message: String) -> Result<AskId, Refusal<T>> {
        if caller == target {
            return Err(Refusal::Yourself);
        }
        if let Some(caller) = self.answering(caller) {
            return Err(Refusal::Answering { caller });
        }
        if let Some(direct) = self.waits_on(target, caller) {
            return Err(Refusal::Circle {
                tab: target,
                direct,
            });
        }
        let made = self.made.entry(caller).or_default();
        if *made >= MAX_ASKS {
            return Err(Refusal::TooMany);
        }
        *made += 1;
        self.last += 1;
        let id = AskId(self.last);
        self.asks.push(Ask {
            id,
            caller,
            target,
            message,
            state: State::Queued,
            waited: true,
        });
        Ok(id)
    }

    pub fn get(&self, id: AskId) -> Option<&Ask<T>> {
        self.asks.iter().find(|a| a.id == id)
    }

    /// The ask to give `target` now: none while it has one.
    pub fn next(&self, target: T) -> Option<AskId> {
        if self.answering(target).is_some() {
            return None;
        }
        self.queued(target).next().map(|a| a.id)
    }

    pub fn delivered(&mut self, id: AskId) {
        if let Some(a) = self.asks.iter_mut().find(|a| a.id == id) {
            a.state = State::Given;
        }
    }

    /// `tab` works: the ask it was given is its turn.
    pub fn turn_began(&mut self, tab: T) {
        for a in &mut self.asks {
            if a.target == tab && a.state == State::Given {
                a.state = State::Running;
            }
        }
    }

    /// `target`'s turn ended: the ask it ran. None when the turn was no call.
    pub fn ended(&mut self, target: T) -> Option<Finished<T>> {
        self.finish(|a| a.target == target && a.state == State::Running)
    }

    /// `target` can't go on (it failed, or can't start): the ask it had, its turn begun or not.
    pub fn gave_up(&mut self, target: T) -> Option<Finished<T>> {
        self.finish(|a| a.target == target && a.state != State::Queued)
    }

    /// `tab`'s own turn ended: it may ask again.
    pub fn caller_turn_ended(&mut self, tab: T) {
        self.made.remove(&tab);
    }

    /// The caller waits no more; the ask goes on, still a call. None: it ended already.
    pub fn timed_out(&mut self, id: AskId) -> Option<Waiting> {
        let a = self.asks.iter_mut().find(|a| a.id == id)?;
        a.waited = false;
        Some(match a.state {
            State::Queued => Waiting::InQueue,
            State::Given | State::Running => Waiting::Running,
        })
    }

    /// `caller` was stopped: everything it asked goes.
    pub fn withdraw(&mut self, caller: T) -> Withdrawn<T> {
        self.made.remove(&caller);
        let mut gone = Withdrawn {
            queued: Vec::new(),
            running: Vec::new(),
        };
        self.asks.retain(|a| {
            if a.caller == caller {
                let list = match a.state {
                    State::Queued => &mut gone.queued,
                    State::Given | State::Running => &mut gone.running,
                };
                list.push((a.id, a.target));
            }
            a.caller != caller
        });
        gone
    }

    /// You turned down an ask waiting in line.
    pub fn dismiss(&mut self, id: AskId) -> Option<Finished<T>> {
        self.finish(|a| a.id == id && a.state == State::Queued)
    }

    pub fn close(&mut self, tab: T) -> Closed<T> {
        let mut asked = Vec::new();
        while let Some(done) = self.finish(|a| a.target == tab) {
            asked.push(done);
        }
        Closed {
            asked,
            withdrawn: self.withdraw(tab),
        }
    }

    /// Whose call `tab` is answering.
    pub fn answering(&self, tab: T) -> Option<T> {
        self.asks
            .iter()
            .find(|a| a.target == tab && a.state != State::Queued)
            .map(|a| a.caller)
    }

    /// The asks in line for `target`, oldest first.
    pub fn queued(&self, target: T) -> impl Iterator<Item = &Ask<T>> {
        self.asks
            .iter()
            .filter(move |a| a.target == target && a.state == State::Queued)
    }

    /// Whether `tab` waits for an answer from `on`, itself (true) or through other tabs (false).
    fn waits_on(&self, tab: T, on: T) -> Option<bool> {
        let mut seen = vec![tab];
        let mut at = 0;
        while let Some(&from) = seen.get(at) {
            for a in self.asks.iter().filter(|a| a.waited && a.caller == from) {
                if a.target == on {
                    return Some(from == tab);
                }
                if !seen.contains(&a.target) {
                    seen.push(a.target);
                }
            }
            at += 1;
        }
        None
    }

    fn finish(&mut self, which: impl Fn(&Ask<T>) -> bool) -> Option<Finished<T>> {
        let at = self.asks.iter().position(which)?;
        let a = self.asks.remove(at);
        Some(Finished {
            id: a.id,
            caller: a.caller,
            waited: a.waited,
        })
    }
}

impl<T: Copy> Refusal<T> {
    /// What the caller's agent reads; `name` gives a tab's handle.
    pub fn words(&self, name: impl Fn(T) -> String) -> String {
        match self {
            Refusal::Yourself => "that's this tab; ask another one".into(),
            Refusal::Answering { caller } => format!(
                "this tab is answering a call from `{}` and can't call other tabs now; your final message is sent \
                 back to it",
                name(*caller)
            ),
            Refusal::Circle { tab, direct: true } => {
                format!("`{}` is waiting on you; answer it first", name(*tab))
            }
            Refusal::Circle { tab, direct: false } => format!(
                "`{}` is waiting on a tab that waits on you; answer first",
                name(*tab)
            ),
            Refusal::TooMany => format!("too many asks this turn ({MAX_ASKS} at most)"),
        }
    }
}

#[cfg(test)]
#[path = "calls_tests.rs"]
mod tests;
