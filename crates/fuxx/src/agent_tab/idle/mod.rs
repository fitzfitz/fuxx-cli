//! Idle agent tabs (M11ba): a finished tab does nothing and sends nothing. A model, effort or
//! mode picked outside a turn is held (`Step::Held`) until your next message, which applies
//! every held change and then goes.

use std::collections::HashSet;
use std::time::Duration;

use fuxx_term::procs::Proc;

use super::*;

mod left;
mod own;
pub(crate) use left::{Left, left_running};
pub(crate) use own::{is_shell, own_at_start, sleepable, sleeps_on};

/// How long a tab stays quiet before its agent's process is ended (your call, 2026-12-28: "naikin jadi 10 menit"; it was
/// 5). The sleep costs no more than the wait did: a resumed conversation still finds the provider's prompt cache, or
/// pays for one uncached message, as it would have awake.
pub(crate) const IDLE_AFTER: Duration = Duration::from_secs(10 * 60);

/// How long after the agent starts its own helpers (your MCP servers…) count as its own: Task 0
/// found them all there within 20 seconds, and the same 10 minutes later. What starts with its first tool call or later
/// doesn't (`own_at_start`).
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

/// How many things a tab still runs, as it is said (M11bl): only of a finished, awake one.
pub(crate) fn shown_running(status: Status, asleep: bool, running: usize) -> usize {
    match status {
        Status::Done | Status::Idle if !asleep => running,
        _ => 0,
    }
}

/// A tab's sleep: asleep (its agent's process ended after 10 quiet minutes), the 10-minute timer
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
    /// When the agent's first tool call began: (its pid, when).
    first_call: Option<(u32, Instant)>,
    /// A scene's tab has no process: the pid it says it has.
    #[cfg(feature = "ui-shots")]
    shot_pid: Option<u32>,
    /// A message went mid-turn (the agent takes it at once) while changes were held: that turn's
    /// end applies them.
    pub(super) sent: bool,
    /// Enter again while the check ran: once the first message goes, what was added goes too.
    again: bool,
    /// A login retry waits for the check (`wake_first`): it runs once the agent may start.
    pub(super) login: bool,
}

/// The conversation `id` is open in a fuxx tab other than `tab` (`open`: a window's agent tabs
/// with their conversations): no two fuxx tabs on one session.
pub(crate) fn other_tab_holds(
    open: &[(fuxx_workspace::model::TabId, String)],
    tab: fuxx_workspace::model::TabId,
    id: &str,
) -> bool {
    open.iter().any(|(t, i)| *t != tab && i == id)
}

/// Conversation `id` is open in a fuxx tab other than `tab`: in this window (`here`, its agent
/// tabs, read by the Workspace being updated) or in another one.
pub(crate) fn fuxx_tab_holds(
    here: &[(fuxx_workspace::model::TabId, String)],
    tab: fuxx_workspace::model::TabId,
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

/// The box once the message that woke the tab (`sent`) went: what was typed after it while the
/// check ran; an edit elsewhere stays whole.
pub(crate) fn after_wake_box(text: &str, sent: &str) -> String {
    match text.strip_prefix(sent) {
        Some(rest) => rest.trim_start().to_string(),
        None => text.to_string(),
    }
}

/// What a start resumes, as a restart's: the conversation once a message was `spoken`, else the
/// one the tab was opened on (never the empty session its first start opened).
pub(crate) fn resume_on_start(
    spoken: bool,
    conversation: Option<String>,
    resumed: Option<String>,
) -> Option<String> {
    if spoken {
        conversation.or(resumed)
    } else {
        resumed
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
            // A Rewind or Fork's branch is made by its first message: until then it stays awake (unless it was refused).
            starting: self.starts_up()
                || self.ending
                || (self.unopened_branch().is_some() && !self.exited),
        }
    }

    /// Its agent's process was ended after 10 quiet minutes; your next message starts it again.
    pub fn asleep(&self) -> bool {
        self.idle.asleep
    }

    pub(crate) fn agent_pid(&self) -> Option<u32> {
        #[cfg(feature = "ui-shots")]
        if self.idle.shot_pid.is_some() {
            return self.idle.shot_pid;
        }
        self.process.as_ref()?.pid().map(|pid| pid as u32)
    }

    /// After every change: the agent's own helpers are read once it has settled; while quiet
    /// the 10 minutes run (from when it became quiet), and anything running drops them.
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
                .spawn(async { fuxx_term::procs::ps_table() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.idle.timer = None;
                if this.sleeps_on(pid, &this.busy(), table.as_deref()) {
                    this.fall_asleep(cx);
                } else {
                    // Something of its own still runs, or the list couldn't be read: another
                    // 10 minutes, and what runs is told (M11bl).
                    this.watch_idle(cx);
                    this.read_leftovers(cx);
                }
            });
        }));
    }

    /// Not paused, not asleep, nothing running by `busy`: the timer's "still".
    fn still(&self, busy: &Busy) -> bool {
        !self.paused && !self.idle.asleep && quiet(busy)
    }

    /// Whether the tab may sleep now, by the timer's own rule (`sleepable`) on `table` (the
    /// last read's: whether Sleep is offered).
    pub(crate) fn can_sleep_now(&self, table: &[Proc]) -> bool {
        let baseline = self.idle.baseline.as_ref();
        let still = self.still(&self.busy());
        sleepable(self.agent_pid(), still, baseline, table, &self.helper_of())
    }

    /// Whether agent `pid`, kept awake by `busy`, sleeps on `fresh`, the list read just now (`own::sleeps_on`).
    pub(super) fn sleeps_on(&self, pid: u32, busy: &Busy, fresh: Option<&[Proc]>) -> bool {
        let baseline = self.idle.baseline.as_ref();
        let still = self.still(busy);
        sleeps_on(
            pid,
            self.agent_pid(),
            still,
            baseline,
            fresh,
            &self.helper_of(),
        )
    }

    /// What runs under agent `pid` on `table`, besides itself and the helpers it started with; none until those were
    /// read (which this asks for).
    pub(super) fn left_running(
        &mut self,
        pid: u32,
        table: &[Proc],
        cx: &mut Context<Self>,
    ) -> Option<Left> {
        self.read_baseline(pid, cx);
        let (_, own) = self.idle.baseline.as_ref().filter(|(p, _)| *p == pid)?;
        Some(left_running(table, pid, own, &self.helper_of()))
    }

    /// Which helper of the agent's own a shell and all under it are, as its provider says.
    fn helper_of(&self) -> impl Fn(&[&str]) -> Option<&'static str> {
        let provider = self.provider;
        move |group| provider?.own_helper(group)
    }

    /// M11bb's Sleep: the process list read afresh (off the UI thread), then the tab falls
    /// asleep only when the timer's rule holds on it (nothing it started is left running).
    pub(crate) fn sleep_now(&mut self, cx: &mut Context<Self>) {
        let Some(pid) = self.agent_pid() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let table = cx
                .background_executor()
                .spawn(async { fuxx_term::procs::ps_table() })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.sleeps_on(pid, &this.busy(), table.as_deref()) {
                    this.idle.timer = None;
                    this.fall_asleep(cx);
                }
            });
        })
        .detach();
    }

    /// A tool call began: this process's first one is remembered.
    pub(super) fn note_first_call(&mut self) {
        let Some(pid) = self.agent_pid() else {
            return;
        };
        if self.idle.first_call.is_none_or(|(p, _)| p != pid) {
            self.idle.first_call = Some((pid, Instant::now()));
        }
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
            let read = async { (fuxx_term::procs::ps_table(), fuxx_term::procs::ages()) };
            let (table, ages) = cx.background_executor().spawn(read).await;
            let _ = this.update(cx, |this, _| {
                this.idle.reading = None;
                if let Some(table) = table {
                    let call = this.idle.first_call.filter(|(p, _)| *p == pid);
                    let since_call = call.map(|(_, at)| at.elapsed());
                    let own = own_at_start(&table, pid, ages.as_ref(), since_call);
                    this.idle.baseline = Some((pid, own));
                }
            });
        });
        self.idle.reading = Some((pid, task));
    }

    /// 10 quiet minutes: the agent's process ends as "Open in classic view" ends it (no exit
    /// row), and the tab is asleep. Held changes stay held; nothing else changes.
    pub(crate) fn fall_asleep(&mut self, cx: &mut Context<Self>) {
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
            Wake::Wait => {
                self.idle.again = true;
                true
            }
            Wake::Check => {
                self.idle.waking = true;
                cx.emit(AgentTabEvent::ResumeAsked(Some(text.to_string())));
                true
            }
        }
    }

    /// The Workspace answered the message's check (sent, or why not).
    pub(crate) fn checked(&mut self) {
        self.idle.waking = false;
    }

    /// Asleep: a start that isn't the box's message (a lane's box, `/compact`, a login retry)
    /// waits for the same check as your message first. True: it waits (its caller holds it).
    pub(crate) fn wake_first(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.idle.asleep {
            return false;
        }
        if !self.idle.waking {
            self.idle.waking = true;
            cx.emit(AgentTabEvent::ResumeAsked(None));
        }
        true
    }

    /// The check said yes, with `sent` gone (or none: a held start). Enter pressed again
    /// meanwhile: only what was added after it goes. Else the box is cleared if it still holds
    /// `sent`, and an edit stays whole (R13).
    pub(crate) fn after_wake(&mut self, sent: &str, again: bool, cx: &mut Context<Self>) {
        let now = self.composer.read(cx).text().to_string();
        let added = after_wake_box(&now, sent);
        if now == sent || (again && now.starts_with(sent) && !added.trim().is_empty()) {
            self.composer
                .update(cx, |c, cx| c.set_text(String::new(), cx));
        }
        if again && now != sent && now.starts_with(sent) && !added.trim().is_empty() {
            self.send(added, cx);
        }
    }

    /// Enter again while the check ran (taken: it counts once).
    pub(crate) fn take_again(&mut self) -> bool {
        std::mem::take(&mut self.idle.again)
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

    /// A scene's tab runs as process `pid`, with no helpers of its own.
    #[cfg(feature = "ui-shots")]
    pub fn shot_runs(&mut self, pid: u32) {
        self.idle.shot_pid = Some(pid);
        self.idle.baseline = Some((pid, HashSet::new()));
    }

    /// Its message's check runs.
    #[cfg(feature = "ui-shots")]
    pub fn shot_waking(&self) -> bool {
        self.idle.waking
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
mod tests;
