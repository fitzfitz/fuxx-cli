//! The compaction line (the compaction chore, 2026-12-05): a Native tab's agent compacts its conversation, and the
//! chat says so in one notice row that changes in place — "Compacting conversation…" (breathing) while it
//! runs, then how it went. Owns: the words and which change a report makes; the conversation applies the change.

use crate::providers::Compaction;
use std::collections::HashSet;

pub const COMPACTING: &str = "Compacting conversation\u{2026}";
pub const COMPACTED: &str =
    "Conversation compacted \u{b7} earlier details are kept only as a summary";
pub const STOPPED: &str = "Compaction stopped";

/// One breath of the "Compacting…" line, and how dim it gets at its middle.
pub const PULSE_MS: u64 = 1600;
pub const PULSE_LOW: f32 = 0.45;

/// The line's opacity at `t` (0..1) of a breath: full, down to `PULSE_LOW`, back up.
pub fn pulse_opacity(t: f32) -> f32 {
    let wave = (1.0 + (t * std::f32::consts::TAU).cos()) / 2.0;
    PULSE_LOW + (1.0 - PULSE_LOW) * wave
}

/// The line a compaction's end leaves; none while it runs.
pub fn outcome(state: &Compaction) -> Option<String> {
    Some(match state {
        Compaction::Running => return None,
        Compaction::Done => COMPACTED.to_string(),
        Compaction::Failed(why) if why.trim().is_empty() => "Couldn't compact".to_string(),
        Compaction::Failed(why) => format!("Couldn't compact: {}", why.trim()),
        Compaction::Stopped => STOPPED.to_string(),
    })
}

/// What a report does to the chat.
#[derive(Debug, PartialEq)]
pub enum Change {
    Nothing,
    /// A new notice row.
    Add(String),
    /// The "Compacting…" row says this instead.
    Settle(String),
}

/// The compaction running (its id), if any, and those that ended: a report for an ended one changes nothing.
#[derive(Clone, Debug, Default)]
pub struct Compactions {
    running: Option<String>,
    ended: HashSet<String>,
}

impl Compactions {
    /// Compaction `id` reports `state`.
    pub fn on(&mut self, id: &str, state: &Compaction) -> Change {
        if self.ended.contains(id) {
            return Change::Nothing;
        }
        let Some(line) = outcome(state) else {
            if self.running.is_some() {
                return Change::Nothing;
            }
            self.running = Some(id.to_string());
            return Change::Add(COMPACTING.to_string());
        };
        self.ended.insert(id.to_string());
        if self.running.as_deref() == Some(id) {
            self.running = None;
            Change::Settle(line)
        } else {
            Change::Add(line)
        }
    }

    /// The turn ended: one still running never got its end, so it stopped.
    pub fn turn_ended(&mut self) -> Change {
        match self.running.take() {
            Some(id) => {
                self.ended.insert(id);
                Change::Settle(STOPPED.to_string())
            }
            None => Change::Nothing,
        }
    }
}

#[cfg(test)]
mod tests;
