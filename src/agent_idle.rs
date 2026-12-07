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

/// How long after the agent starts its own helpers (your MCP servers…) count as its own: Task 0
/// found them all there within 20 seconds, and the same 10 minutes later.
const SETTLE: Duration = Duration::from_secs(20);

/// The status worded for a tab (its pill, sidebar row, tab tooltip, status bar): Idle while
/// asleep. Marks, notifications and scripts keep the status underneath. A busy tab is never
/// asleep: Working and Waiting stay (a guard).
pub(crate) fn shown(status: Status, asleep: bool) -> Status {
    match status {
        Status::Done | Status::Idle if asleep => Status::Idle,
        other => other,
    }
}

/// A tab's sleep: asleep (its agent's process ended after 5 quiet minutes), the 5-minute timer
/// while quiet, and the agent's own helpers read once it had settled.
#[derive(Default)]
pub(crate) struct IdleState {
    asleep: bool,
    /// Its message's check runs (`ResumeAsked`): Enter again waits.
    waking: bool,
    timer: Option<Task<()>>,
    /// The agent's own descendants, read `SETTLE` after it started: (its pid, theirs).
    baseline: Option<(u32, HashSet<u32>)>,
    reading: Option<(u32, Task<()>)>,
    /// A message went mid-turn (the agent takes it at once) while changes were held: that turn's
    /// end applies them.
    pub(super) sent: bool,
}

/// The conversation `id` is open in a fuxx tab other than `tab` (`open`: a window's agent tabs
/// with their conversations): no two fuxx tabs on one session.
pub(crate) fn other_tab_holds(
    open: &[(crate::layout_model::TabId, String)],
    tab: crate::layout_model::TabId,
    id: &str,
) -> bool {
    open.iter().any(|(t, i)| *t != tab && i == id)
}

/// Conversation `id` is open in a fuxx tab other than `tab`: in this window (`here`, its agent
/// tabs, read by the Workspace being updated) or in another one.
pub(crate) fn fuxx_tab_holds(
    here: &[(crate::layout_model::TabId, String)],
    tab: crate::layout_model::TabId,
    id: &str,
    this_window: gpui::WindowId,
    cx: &App,
) -> bool {
    other_tab_holds(here, tab, id)
        || cx
            .windows()
            .into_iter()
            .filter(|w| w.window_id() != this_window)
            .filter_map(|w| w.downcast::<crate::workspace::Workspace>())
            .filter_map(|w| w.read(cx).ok())
            .any(|ws| ws.agent_conversations(cx).iter().any(|i| i == id))
}

/// What an asleep tab says when another fuxx tab has its conversation open.
pub(crate) fn fuxx_tab_notice(label: &str) -> String {
    format!("{label} is open on this conversation in another fuxx tab — close it there first")
}

/// What your message does: on an asleep tab, the Workspace first checks that nothing else holds
/// the conversation (`Check`); while that check runs, Enter again waits (your text stays in the
/// box until the first goes); an awake tab sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wake {
    Check,
    Wait,
    Send,
}

pub(crate) fn wake_step(asleep: bool, waking: bool) -> Wake {
    match (asleep, waking) {
        (true, false) => Wake::Check,
        (true, true) => Wake::Wait,
        (false, _) => Wake::Send,
    }
}

/// What keeps a tab awake: a turn running, something waiting for you (a permission or the
/// agent's question), a live subagent, a running tool or background shell, a message held for
/// the process, a held `/new` or `/compact`, a start or restart in flight (or a branch not yet made).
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

/// The processes under `root` (by parent, all the way down, or still in its process group —
/// the sleep ends the whole group) still running that weren't there once the agent had started
/// (`baseline`: its MCP servers and helpers) — a dev server or a watcher a turn left behind.
/// Zombies have ended. In the table's order.
pub(crate) fn new_descendants(table: &[Proc], root: u32, baseline: &HashSet<u32>) -> Vec<u32> {
    let mut under: HashSet<u32> = [root].into();
    under.extend(table.iter().filter(|p| p.pgid == root).map(|p| p.pid));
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

/// At a turn's end, with `waiting` changes held and `queued` messages typed meanwhile (or one
/// `sent` mid-turn): what runs, in order — the held changes first ("apply"), then the messages
/// ("flush"). With nothing typed, the changes stay held for your next message.
pub(crate) fn send_order(waiting: usize, queued: usize, sent: bool) -> Vec<&'static str> {
    match (waiting, queued, sent) {
        (0, 0, _) => Vec::new(),
        (0, _, _) => vec!["flush"],
        (_, 0, false) => Vec::new(),
        (_, 0, true) => vec!["apply"],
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
            // A Rewind or Fork's branch is made by its first message: until then it stays awake.
            starting: self.booting || self.ending || (self.run.branched && !self.run.started),
        }
    }

    /// Its agent's process was ended after 5 quiet minutes; your next message starts it again.
    pub fn asleep(&self) -> bool {
        self.idle.asleep
    }

    fn agent_pid(&self) -> Option<u32> {
        self.process.as_ref()?.pid().map(|pid| pid as u32)
    }

    /// After every change: the agent's own helpers are read once it has settled; while quiet
    /// the 5 minutes run (from when it became quiet), and anything running drops them.
    pub(crate) fn watch_idle(&mut self, cx: &mut Context<Self>) {
        let Some(pid) = self.agent_pid() else {
            self.idle.timer = None;
            return;
        };
        self.read_baseline(pid, cx);
        if self.idle.asleep || self.paused || !quiet(&self.busy()) {
            self.idle.timer = None;
            return;
        }
        if self.idle.timer.is_some() {
            return;
        }
        self.idle.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(IDLE_AFTER).await;
            let table = cx
                .background_executor()
                .spawn(async { crate::procs::ps_table() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.idle.timer = None;
                let still = this.agent_pid() == Some(pid)
                    && !this.paused
                    && !this.idle.asleep
                    && quiet(&this.busy());
                let sleeps = still
                    && (this.idle.baseline.as_ref())
                        .filter(|(p, _)| *p == pid)
                        .is_some_and(|(_, own)| may_sleep(table.as_deref(), pid, own));
                if sleeps {
                    this.fall_asleep(cx);
                } else {
                    // Something of its own still runs, or the list couldn't be read: another
                    // 5 minutes.
                    this.watch_idle(cx);
                }
            });
        }));
    }

    /// The agent's own helpers, read once (per process) `SETTLE` after it started, off the UI
    /// thread. Unread: read again on the next change.
    fn read_baseline(&mut self, pid: u32, cx: &mut Context<Self>) {
        let known = |slot: Option<u32>| slot == Some(pid);
        if known(self.idle.baseline.as_ref().map(|b| b.0))
            || known(self.idle.reading.as_ref().map(|r| r.0))
        {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let table = cx
                .background_executor()
                .spawn(async { crate::procs::ps_table() })
                .await;
            let _ = this.update(cx, |this, _| {
                this.idle.reading = None;
                if let Some(table) = table {
                    let own = new_descendants(&table, pid, &HashSet::new());
                    this.idle.baseline = Some((pid, own.into_iter().collect()));
                }
            });
        });
        self.idle.reading = Some((pid, task));
    }

    /// 5 quiet minutes: the agent's process ends as "Open in classic view" ends it (no exit
    /// row), and the tab is asleep. Held changes stay held; nothing else changes.
    fn fall_asleep(&mut self, cx: &mut Context<Self>) {
        self.end_process();
        self.idle = IdleState {
            asleep: true,
            ..IdleState::default()
        };
        cx.emit(AgentTabEvent::Asleep(true));
        self.after_change(false, cx);
    }

    /// Your message on an asleep tab (`send`): true when it went to the Workspace's check (or
    /// waits for the one running); the text stays in the box until it is sent.
    pub(crate) fn wake_for(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        match wake_step(self.idle.asleep, self.idle.waking) {
            Wake::Send => false,
            Wake::Wait => true,
            Wake::Check => {
                self.idle.waking = true;
                cx.emit(AgentTabEvent::ResumeAsked(text.to_string()));
                true
            }
        }
    }

    /// The Workspace answered the message's check (sent, or why not).
    pub(crate) fn checked(&mut self) {
        self.idle.waking = false;
    }

    /// The agent starts again (your message, a shared command, "Open in classic view"): the
    /// tab is awake. `starting`: its held changes become what it starts with, each leaving its
    /// "Switched to …" line.
    pub(crate) fn wake(&mut self, starting: bool, cx: &mut Context<Self>) {
        self.idle.waking = false;
        if !self.idle.asleep {
            return;
        }
        self.idle.asleep = false;
        if starting {
            self.start_with_waiting(true, cx);
        }
        cx.emit(AgentTabEvent::Asleep(false));
    }

    /// A scene's tab falls asleep now (it has no process, so no timer).
    #[cfg(feature = "ui-shots")]
    pub fn shot_sleep(&mut self, cx: &mut Context<Self>) {
        self.fall_asleep(cx);
    }

    /// The status its pill words: Idle while asleep.
    pub(crate) fn worded_status(&self) -> Status {
        shown(self.shown_status(), self.idle.asleep)
    }

    /// Your message is going: every held change is carried out first, by today's steps (live
    /// where the agent takes it, else a restart on the same conversation, which then holds the
    /// message until the agent is back).
    pub(crate) fn apply_held(&mut self, cx: &mut Context<Self>) {
        // Asleep: waking makes them its start settings (`wake`).
        if self.waiting.is_empty() || self.idle.asleep {
            return;
        }
        let changes = std::mem::take(&mut self.waiting);
        self.apply_changes(changes, true, cx);
    }
}

#[cfg(test)]
#[path = "agent_idle_tests.rs"]
mod tests;
