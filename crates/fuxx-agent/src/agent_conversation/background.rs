//! The turn-end rule (M11bj): a command still running when its turn ends is a background shell, for every agent — its
//! row stays running, the shells tab counts it, and the call's own later end ends it. No ■: only an agent that says
//! it can stop a shell gives one (`Event::ShellStarted::stop`), and its own word on the call replaces the rule's
//! shell. Your Stop ends the turn's running calls with it; the process ending, a pause and a reopened chat leave such
//! a shell stopped.

use std::time::Instant;

use super::*;
use crate::agent_shells::Shell;
use crate::providers::{LiveTask, ShellEnd, ToolDetail};

impl Conversation {
    /// You pressed Stop: this turn's still-running calls end with it (no shell is kept for them).
    pub fn stop_asked(&mut self) {
        self.stopping = true;
    }

    /// A Stop no turn end followed is forgotten (the process ended or paused, or you sent again).
    pub(super) fn forget_stop(&mut self) {
        self.stopping = false;
    }

    /// `Event::ShellStarted`: a background shell starts, under the call that started it.
    pub(super) fn shell_started(&mut self, event: Event) {
        let Event::ShellStarted {
            id,
            call,
            description,
            command,
            output,
            stop,
            pid,
            since,
        } = event
        else {
            return;
        };
        self.touch_call(&call);
        self.shells.start(Shell {
            id,
            call,
            description,
            command,
            output,
            started: since.unwrap_or_else(Instant::now),
            ended: None,
            last_line: None,
            stop,
            pid,
        });
    }

    /// `Event::ShellsLive`: what the agent says runs now; the shells it no longer names end (no banner: no end was
    /// told).
    pub(super) fn shells_live(&mut self, tasks: Vec<LiveTask>) {
        for call in self.shells.live(tasks, Instant::now()) {
            self.touch_call(&call);
        }
    }

    /// `Event::ShellLine`: a shell's latest output line, as its agent pushed it.
    pub(super) fn shell_line(&mut self, id: &str, line: String) {
        let Some(call) = self.shells.get(id).map(|s| s.call.clone()) else {
            return;
        };
        self.shells.set_last_line(id, Some(line));
        self.touch_call(&call);
    }

    /// A turn ended (before it settles): each of Main's calls still running becomes a shell of its own, unless you
    /// stopped the turn or it failed. A subagent's call and its steps are lanes, never shells.
    pub(super) fn keep_running_calls(&mut self, ok: bool) {
        let stopped = std::mem::take(&mut self.stopping);
        if stopped || !ok {
            return;
        }
        let now = Instant::now();
        for (call, description, command) in self.main_running_calls() {
            self.shells.start(Shell {
                id: call.clone(),
                call,
                description,
                command,
                output: None,
                started: now,
                ended: None,
                last_line: None,
                stop: false,
                pid: None,
            });
        }
    }

    /// A reopened chat's calls that never ended (the app or the agent's process closed while they ran): stopped.
    pub(super) fn stop_replayed_calls(&mut self) {
        let now = Instant::now();
        for (call, description, command) in self.main_running_calls() {
            self.shells.start(Shell {
                id: call.clone(),
                call: call.clone(),
                description,
                command,
                output: None,
                started: now,
                ended: None,
                last_line: None,
                stop: false,
                pid: None,
            });
            self.shells.end(&call, ShellEnd::Stopped, None, now);
            self.touch_call(&call);
        }
    }

    /// Call `id` ended: the rule's shell for it (its id is the call's) ends with it. An agent's own shell ends by
    /// its own word (Claude's background Bash call ends at once while its shell runs on).
    pub(super) fn call_ended(&mut self, id: &str, ok: bool) {
        if self
            .shells
            .get(id)
            .is_some_and(|s| s.call == id && s.running())
        {
            let end = if ok { ShellEnd::Done } else { ShellEnd::Failed };
            self.shells.end(id, end, None, Instant::now());
        }
    }

    /// Main's commands still running and not yet a shell: (id, its row's words, its command). Only a command is a
    /// shell: another call still waiting (a question waiting on you) settles as any call does.
    fn main_running_calls(&self) -> Vec<(String, String, String)> {
        self.items
            .iter()
            .filter_map(|i| match i {
                Item::Tool {
                    id,
                    running: true,
                    parent: None,
                    summary,
                    detail: Some(ToolDetail::Command(command)),
                    ..
                } if !self.lanes.iter().any(|l| l.id == *id)
                    && self.shells.running_for_call(id).is_none() =>
                {
                    Some((id.clone(), summary.clone(), command.clone()))
                }
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "background_tests.rs"]
mod tests;
