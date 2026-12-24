//! The typing sign (chore after M11bh, 2026-12-15): while a remote tab works, its topic shows "typing…". The chat
//! app clears a sign after a few seconds, so the app asks `typing` once a second and each working tab gets a sign
//! every `Limits::typing_every_ms`. Only tabs that are remote, have a topic, and work with nothing waiting on you.

use crate::{Out, Remote};

impl Remote {
    /// The typing signs due at `now_ms` (any monotonic clock in milliseconds).
    pub fn typing(&mut self, now_ms: u64) -> Vec<Out> {
        let mut out = Vec::new();
        let every = self.limits().typing_every_ms;
        for (tab, t) in &self.tabs {
            let (true, Some(thread)) = (t.on, t.thread) else {
                continue;
            };
            if !self.push.seen.get(tab).is_some_and(|s| s.working) {
                continue;
            }
            let due = self
                .push
                .typed
                .get(tab)
                .is_none_or(|last| now_ms.saturating_sub(*last) >= every);
            if due {
                self.push.typed.insert(*tab, now_ms);
                out.push(Out::Typing { thread });
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "typing_tests.rs"]
mod tests;
