//! What an agent's last turn left running (M11bl): the processes the sleep rule finds under the agent once its turn and
//! subagents are over, each whole tree as one row, and the agent's own helpers by name. A process counts once two reads
//! in a row saw it (a hook finishing with the turn never shows). The reading is `read`. Must not: end a process, or
//! put a command line anywhere but the screen.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use fuxx_agent::agent_shells::{Shells, Tone, tab_words};
use fuxx_term::procs::Proc;
use gpui::Context;

use super::idle::{Busy, Left, is_shell};
use super::{AgentTab, BoxMenu};

pub(crate) mod read;

/// One process left running, with all under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Leftover {
    pub pid: u32,
    /// What runs: the first program under it that is no shell.
    pub command: String,
    pub started: Instant,
}

/// A tab's leftovers, as last read.
#[derive(Default)]
pub(crate) struct Leftovers {
    rows: Vec<Leftover>,
    helpers: Vec<&'static str>,
    /// The top processes the last read saw.
    seen: HashSet<u32>,
    /// A turn or a subagent ran since the last watch: its end starts one.
    in_turn: bool,
    /// How many listed shells ran, as last told.
    listed: usize,
}

impl Leftovers {
    /// One read: what runs (`left`), the process list it is from and how long each process has run. Whether what is
    /// shown changed.
    pub(crate) fn note(
        &mut self,
        left: &Left,
        table: &[Proc],
        ages: &HashMap<u32, Duration>,
        now: Instant,
    ) -> bool {
        let tops: Vec<&Proc> = table
            .iter()
            .filter(|p| left.work.contains(&p.pid) && !left.work.contains(&p.ppid))
            .collect();
        let rows: Vec<Leftover> = tops
            .iter()
            .filter(|p| self.seen.contains(&p.pid))
            .map(|p| match self.rows.iter().find(|r| r.pid == p.pid) {
                Some(row) => row.clone(),
                None => Leftover {
                    pid: p.pid,
                    command: command_of(p, left, table),
                    started: ages
                        .get(&p.pid)
                        .and_then(|age| now.checked_sub(*age))
                        .unwrap_or(now),
                },
            })
            .collect();
        self.seen = tops.iter().map(|p| p.pid).collect();
        let changed = rows != self.rows || left.helpers != self.helpers;
        self.rows = rows;
        self.helpers.clone_from(&left.helpers);
        changed
    }

    /// `running` listed shells run now. Whether one ended: what was read while it ran could be its own, so that is
    /// forgotten.
    pub(crate) fn listed(&mut self, running: usize) -> bool {
        let ended = running < std::mem::replace(&mut self.listed, running);
        if ended {
            self.rows.clear();
            self.seen.clear();
        }
        ended
    }

    pub(crate) fn rows(&self) -> &[Leftover] {
        &self.rows
    }

    /// The agent's own helpers that run: never counted.
    pub(crate) fn helpers(&self) -> &[&'static str] {
        &self.helpers
    }

    /// Nothing is known any more (a turn starts, the process ended).
    pub(crate) fn clear(&mut self) {
        *self = Leftovers::default();
    }
}

/// What tree `top` runs: `top` itself, or the first program under it that is no shell.
fn command_of(top: &Proc, left: &Left, table: &[Proc]) -> String {
    let mut at = top;
    while is_shell(&at.args) {
        let under = |p: &&Proc| p.ppid == at.pid && left.work.contains(&p.pid);
        let mut children = table.iter().filter(under);
        let first = children.clone().next();
        match children.find(|p| !is_shell(&p.args)).or(first) {
            Some(child) => at = child,
            // Shells all the way down: the first says what it runs.
            None => at = top,
        }
        if at.pid == top.pid {
            break;
        }
    }
    // `ps` writes a newline as `\012`: the first line says enough.
    at.args
        .split("\\012")
        .next()
        .unwrap_or_default()
        .to_string()
}

/// How many things still run once the agent is finished: the listed shells, else the leftovers (never both, so
/// nothing is counted twice). None while a turn or a subagent runs, or something waits for you.
pub(crate) fn still_running(busy: &Busy, shells: usize, leftovers: usize) -> usize {
    match (over(busy), shells) {
        (false, _) => 0,
        (true, 0) => leftovers,
        (true, n) => n,
    }
}

/// Whether the process list is read once more: for an open popover, or while `work` was seen that no `listed` shell
/// could be.
fn read_again(work: bool, listed: usize, popover: bool) -> bool {
    popover || (work && listed == 0)
}

/// The turn and its subagents are over.
fn over(busy: &Busy) -> bool {
    !(busy.turn || busy.waiting || busy.lanes)
}

/// The shells pill's words and colour with `leftovers` counted in; none when there is nothing to show.
pub(crate) fn pill(shells: &Shells, leftovers: usize) -> Option<(String, Tone)> {
    if leftovers == 0 {
        return (!shells.is_empty()).then(|| (tab_words(shells), shells.tone()));
    }
    let (done, all) = shells.counts();
    let count = format!("{done}/{}", all + leftovers);
    Some(match shells.tone() {
        Tone::Failed => (format!("{count} \u{2715}"), Tone::Failed),
        Tone::Running | Tone::Done => (count, Tone::Running),
    })
}

impl AgentTab {
    /// How many things still run now that the agent is finished (`still_running`); none for an asleep or ended one.
    pub(crate) fn still_running(&self) -> usize {
        if self.agent_pid().is_none() {
            return 0;
        }
        still_running(
            &self.busy(),
            self.listed_running(),
            self.leftovers.rows().len(),
        )
    }

    /// How many listed shells run.
    fn listed_running(&self) -> usize {
        let (done, all) = self.conversation.shells().counts();
        all - done
    }

    /// The leftovers to show: none while a listed shell runs (one of them could be its own).
    pub(crate) fn shown_leftovers(&self) -> &[Leftover] {
        if self.shells_running() {
            return &[];
        }
        self.leftovers.rows()
    }

    /// The shells pill's words and colour; none when there is nothing to show.
    pub(crate) fn shells_pill(&self) -> Option<(String, Tone)> {
        pill(self.conversation.shells(), self.shown_leftovers().len())
    }

    /// After every change: a turn's end, or a listed shell's, starts the reading; a turn starting, or the process
    /// gone, clears what was known.
    pub(crate) fn watch_leftovers(&mut self, cx: &mut Context<Self>) {
        let busy = !over(&self.busy());
        let ended = self.leftovers.listed(self.listed_running());
        if busy || self.agent_pid().is_none() {
            self.leftovers.clear();
            self.leftovers.in_turn = busy;
        } else if std::mem::take(&mut self.leftovers.in_turn) || ended {
            self.read_leftovers(cx);
        }
    }

    /// Read what this tab's agent left running, now and for as long as there is something to tell.
    pub(crate) fn read_leftovers(&mut self, cx: &mut Context<Self>) {
        // A scene says what runs itself: this Mac's own processes aren't its agent's.
        if cfg!(feature = "ui-shots") {
            return;
        }
        read::watch(cx.weak_entity(), cx);
    }

    /// One read of the process list, for this tab. Whether it needs the next one too: its agent's own helpers aren't
    /// known yet, something was seen, or the popover is open.
    pub(crate) fn note_processes(
        &mut self,
        table: &[Proc],
        ages: &HashMap<u32, Duration>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(pid) = self.agent_pid().filter(|_| over(&self.busy())) else {
            return false;
        };
        let Some(left) = self.left_running(pid, table, cx) else {
            return true;
        };
        if self.leftovers.note(&left, table, ages, Instant::now()) {
            self.after_change(false, cx);
        }
        let popover = matches!(self.menu, Some(BoxMenu::Shells));
        read_again(!left.work.is_empty(), self.listed_running(), popover)
    }
}

#[cfg(test)]
mod tests;
