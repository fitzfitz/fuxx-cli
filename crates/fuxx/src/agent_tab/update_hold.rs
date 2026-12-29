//! An agent tab while its program is updated (M11bk): what you send waits, nothing starts the program, and once the update
//! lets go it all goes on in the same conversation. The update itself is `agent_updates`'.

use super::*;
use crate::agent_updates;

/// What waits for the update.
#[derive(Default)]
pub(super) struct UpdateHold {
    /// A start asked for meanwhile, with the conversation it would have resumed.
    start: Option<Option<String>>,
    /// The check before what waited goes on runs.
    pub(super) checking: bool,
}

/// Whether a tab lets its program be replaced now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rest {
    /// It runs no process.
    NoProcess,
    /// Its process can be ended: nothing runs or waits in it.
    Quiet,
    Busy,
}

/// How a tab rests: `quiet`, nothing runs or waits in it (messages held by the update don't count); `running`, it has a
/// process; `sleeps`, that process has only its own helpers left.
pub(super) fn rest(quiet: bool, running: bool, sleeps: bool) -> Rest {
    match (quiet, running) {
        (false, _) => Rest::Busy,
        (true, false) => Rest::NoProcess,
        (true, true) if sleeps => Rest::Quiet,
        (true, true) => Rest::Busy,
    }
}

/// How what waited goes on once the update lets go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GoOn {
    /// Nothing waited.
    Nothing,
    /// Its process ended for the update (or it slept, or its classic view is open): the Workspace checks first that
    /// nothing else holds the conversation.
    Wake,
    /// The start asked for meanwhile.
    Start,
    /// The process is still there: the messages go to it.
    Send,
}

/// `ended`: asleep or paused; `start`: a start waits; `queued`: messages wait; `booting`: the tab still opens, and sends
/// them itself once it has.
pub(super) fn go_on(ended: bool, start: bool, queued: bool, booting: bool) -> GoOn {
    match (ended, start, queued && !booting) {
        (_, false, false) => GoOn::Nothing,
        (true, _, _) => GoOn::Wake,
        (false, true, _) => GoOn::Start,
        (false, false, true) => GoOn::Send,
    }
}

impl AgentTab {
    /// Its program, as its processes are named.
    pub(crate) fn program(&self) -> Option<&'static str> {
        self.provider.map(|p| p.program())
    }

    /// Its folder, when its menus are kept under `key` and it runs on its agent's active account.
    pub(crate) fn folder_on_active(&self, key: &str, cx: &App) -> Option<PathBuf> {
        let provider = self.provider.filter(|p| p.catalog_key() == key)?;
        let active = crate::accounts::on_active(provider.info().name, &self.start.env, cx);
        active.then(|| self.start.cwd.clone())
    }

    /// Why the messages under the conversation wait.
    pub(super) fn waits_for(&self, cx: &App) -> String {
        let what = if self.held_for_update(cx) {
            "Updating"
        } else {
            "Starting"
        };
        format!("{what} {}\u{2026}", self.label())
    }

    /// Its program is being updated.
    pub(crate) fn held_for_update(&self, cx: &App) -> bool {
        self.program()
            .is_some_and(|program| agent_updates::held(program, cx))
    }

    /// `resume` isn't started now: true while its program is updated (kept for the release).
    pub(super) fn start_waits_for_update(&mut self, resume: &Option<String>, cx: &App) -> bool {
        let held = self.held_for_update(cx);
        if held {
            self.update_hold.start = Some(resume.clone());
        }
        held
    }

    /// A start waits for the update: what is said meanwhile waits with it.
    pub(super) fn start_is_held(&self) -> bool {
        self.update_hold.start.is_some()
    }

    /// Whether its program can be replaced now, by the process list `table` read just now.
    pub(crate) fn rests(&self, table: Option<&[fuxx_term::procs::Proc]>) -> Rest {
        let busy = idle::Busy {
            queued: false,
            ..self.busy()
        };
        let pid = self.agent_pid();
        let sleeps = pid.is_some_and(|pid| self.sleeps_on(pid, &busy, table));
        rest(idle::quiet(&busy), pid.is_some(), sleeps)
    }

    /// The update let go: the messages and the start that waited go on.
    pub(crate) fn update_released(&mut self, cx: &mut Context<Self>) {
        let start = self.update_hold.start.take();
        let ended = self.paused || self.asleep();
        let next = go_on(
            ended,
            start.is_some(),
            !self.queued.is_empty(),
            self.starts_up(),
        );
        self.update_hold.checking = next == GoOn::Wake;
        match next {
            GoOn::Nothing => cx.notify(),
            GoOn::Wake if self.paused => cx.emit(AgentTabEvent::ResumeAsked(None)),
            GoOn::Wake => {
                self.wake_first(cx);
            }
            GoOn::Start => {
                self.spawn_process(start.flatten(), cx);
                self.flush_queued();
                self.after_change(true, cx);
            }
            GoOn::Send => {
                if self.process.is_none() && !self.no_process {
                    let resume = self.conversation_id();
                    self.spawn_process(resume, cx);
                }
                if !self.holds(cx) {
                    self.flush_queued();
                }
                self.after_change(true, cx);
            }
        }
    }
}

#[cfg(test)]
#[path = "update_hold_tests.rs"]
mod tests;
