//! An agent's own list of what runs in the background (M11bl; Claude sends it whole on every change): a shell it
//! named before and names no more has ended, and a task it names that no start has told yet waits `START_WAIT` for
//! one, then is shown by the list's words. Must not: end a shell no list ever named (another agent's, or the turn-end
//! rule's).

use std::collections::HashSet;
use std::time::{Duration, Instant};

use super::{Shell, Shells};
use crate::providers::{LiveTask, ShellEnd};

/// How long a listed task waits for its start (the list can come first) before it is shown without one.
pub const START_WAIT: Duration = Duration::from_secs(2);

/// What the lists said so far.
#[derive(Clone, Debug, Default)]
pub(super) struct Listed {
    /// Every task a list has named, by id: only these end by a later list.
    named: HashSet<String>,
    /// Listed and not started yet, each since when.
    waiting: Vec<(LiveTask, Instant)>,
}

impl Listed {
    /// Task `id` started: it waits no more.
    pub(super) fn started(&mut self, id: &str) {
        self.waiting.retain(|(t, _)| t.id != id);
    }
}

impl Shells {
    /// The agent's list of what runs is now `tasks`. The calls of the shells that ended with it (their own end was
    /// never told: they read stopped).
    pub fn live(&mut self, tasks: Vec<LiveTask>, now: Instant) -> Vec<String> {
        let runs = |id: &str| tasks.iter().any(|t| t.id == id);
        let mut calls = Vec::new();
        for shell in self.list.iter_mut().filter(|s| s.running()) {
            if self.listed.named.contains(&shell.id) && !runs(&shell.id) {
                shell.ended = Some((ShellEnd::Stopped, now));
                calls.push(shell.call.clone());
            }
        }
        self.listed.waiting.retain(|(t, _)| runs(&t.id));
        for task in tasks {
            let new = self.listed.named.insert(task.id.clone());
            if new && self.get(&task.id).is_none() {
                self.listed.waiting.push((task, now));
            }
        }
        calls
    }

    /// Whether a listed task still waits for its start.
    pub fn waits(&self) -> bool {
        !self.listed.waiting.is_empty()
    }

    /// The listed tasks that waited `START_WAIT` get a row with the list's words, no call and no command (a later
    /// start fills it in). Whether any did.
    pub fn promote(&mut self, now: Instant) -> bool {
        let before = self.list.len();
        let list = &mut self.list;
        self.listed.waiting.retain(|(task, since)| {
            if now.saturating_duration_since(*since) < START_WAIT {
                return true;
            }
            list.push(Shell {
                id: task.id.clone(),
                call: String::new(),
                description: task.description.clone(),
                command: String::new(),
                output: None,
                started: *since,
                ended: None,
                stop: task.stop,
                pid: None,
                last_line: None,
            });
            false
        });
        self.list.len() > before
    }
}
