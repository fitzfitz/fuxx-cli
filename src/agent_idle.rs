//! Idle agent tabs (M11ba): a finished tab does nothing and sends nothing. A model, effort or
//! mode picked outside a turn is held (`Step::Held`) until your next message, which applies
//! every held change and then goes.

use std::collections::HashSet;
use std::time::Duration;

use super::*;
use crate::procs::Proc;

/// How long a tab stays quiet before its agent's process is ended (your call: "go with 5
/// minutes"; Claude's prompt cache lives 5 minutes, OpenAI's at least as long).
pub(crate) const IDLE_AFTER: Duration = Duration::from_secs(5 * 60);

/// What keeps a tab awake: a turn running, something waiting for you (a permission or the
/// agent's question), a live subagent, a running tool or background shell, a message held for
/// the process, a held `/new` or `/compact`, a start or restart in flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Busy {
    pub turn: bool,
    pub waiting: bool,
    pub lanes: bool,
    pub tools: bool,
    pub shells: bool,
    pub queued: bool,
    pub held_shared: bool,
    pub starting: bool,
}

/// Nothing runs and nothing waits.
pub(crate) fn quiet(b: &Busy) -> bool {
    !(b.turn
        || b.waiting
        || b.lanes
        || b.tools
        || b.shells
        || b.queued
        || b.held_shared
        || b.starting)
}

/// The processes under `root` (by parent, all the way down) still running that weren't there
/// once the agent had started (`baseline`: its MCP servers and helpers) — a dev server or a
/// watcher a turn left behind. Zombies have ended. In the table's order.
pub(crate) fn new_descendants(table: &[Proc], root: u32, baseline: &HashSet<u32>) -> Vec<u32> {
    let mut under: HashSet<u32> = [root].into();
    // Parents can come after their children in the table: go round until nothing is added.
    loop {
        let before = under.len();
        for p in table {
            if under.contains(&p.ppid) {
                under.insert(p.pid);
            }
        }
        if under.len() == before {
            break;
        }
    }
    table
        .iter()
        .filter(|p| p.pid != root && under.contains(&p.pid))
        .filter(|p| !p.is_zombie() && !baseline.contains(&p.pid))
        .map(|p| p.pid)
        .collect()
}

/// The agent may be ended: the process list was read and shows nothing new running under it.
/// Unread: it stays awake.
pub(crate) fn may_sleep(table: Option<&[Proc]>, root: u32, baseline: &HashSet<u32>) -> bool {
    table.is_some_and(|t| new_descendants(t, root, baseline).is_empty())
}

/// At a turn's end, with `waiting` changes held and `queued` messages typed meanwhile: what
/// runs, in order — the held changes first ("apply"), then the messages ("flush"). With nothing
/// typed, the changes stay held for your next message.
pub(crate) fn send_order(waiting: usize, queued: usize) -> Vec<&'static str> {
    match (waiting, queued) {
        (_, 0) => Vec::new(),
        (0, _) => vec!["flush"],
        _ => vec!["apply", "flush"],
    }
}

impl AgentTab {
    /// What keeps this tab awake now (`quiet` when none).
    pub(crate) fn busy(&self) -> Busy {
        let status = self.status();
        Busy {
            turn: status == Status::Working,
            waiting: status == Status::Waiting || self.conversation.oldest_ask().is_some(),
            lanes: self.conversation.lanes().iter().any(|l| l.status.live()),
            tools: !self.conversation.running_tools().is_empty(),
            shells: self.shells_running(),
            queued: !self.queued.is_empty(),
            held_shared: self.fresh != shared::FreshWait::None,
            starting: self.booting || self.ending,
        }
    }

    /// Your message is going: every held change is carried out first, by today's steps (live
    /// where the agent takes it, else a restart on the same conversation, which then holds the
    /// message until the agent is back).
    pub(crate) fn apply_held(&mut self, cx: &mut Context<Self>) {
        if self.waiting.is_empty() {
            return;
        }
        let changes = std::mem::take(&mut self.waiting);
        self.apply_changes(changes, true, cx);
    }
}

#[cfg(test)]
#[path = "agent_idle_tests.rs"]
mod tests;
