//! agy's daemons on its stream (M11bj, agy 1.5.30): stdout's `result` comes at once while the `run_command` step stays
//! `ACTIVE` (the turn-end rule keeps it running); only the main transcript says the rest — a `GENERIC` `RUNNING` step
//! "running as a background task with task id: `<conv>/task-N`" with its log, a `SYSTEM_MESSAGE` from
//! `sender=<conv>/task-N` when it finished (with its exit code), then the model's reply agy woke for, outside any turn.
//! agy gives fuxx no way to stop one.

use std::collections::HashMap;

use serde_json::Value;

use super::translate::followed_path;
use crate::providers::{Event, ShellEnd};

const RUNS_AS: &str = "running as a background task with task id: ";
const DESCRIBED: &str = "Task Description: ";
const LOGS_AT: &str = "Task logs are available at: ";
const EXITED: &str = "Command exited with code ";

/// What fuxx keeps of agy's daemons.
#[derive(Debug, Default)]
pub(super) struct DaemonShells {
    /// Running, by task id: the step (call) that started each.
    live: HashMap<String, String>,
    /// A daemon ended outside any turn: agy's next reply is the one it woke for.
    waking: bool,
    /// stdout runs a turn (a message was sent, its `result` not yet read).
    in_turn: bool,
    /// The last step stdout delivered: a transcript reply at or before it is a turn's own, read late.
    last_step: Option<i64>,
}

impl DaemonShells {
    /// A message was sent (true) or its turn's `result` read (false).
    pub(super) fn turn(&mut self, running: bool) {
        self.in_turn = running;
    }

    /// stdout delivered step `index`.
    pub(super) fn saw_step(&mut self, index: Option<i64>) {
        self.last_step = self.last_step.max(index);
    }

    /// One line of the main transcript of conversation `conv`.
    pub(super) fn line(&mut self, conv: &str, v: &Value) -> Vec<Event> {
        let content = v["content"].as_str().unwrap_or_default();
        match v["type"].as_str() {
            Some("GENERIC") if v["status"] == "RUNNING" => self.started(conv, v, content),
            Some("SYSTEM_MESSAGE") => self.ended(content),
            Some("PLANNER_RESPONSE")
                if self.waking
                    && !self.in_turn
                    && !content.is_empty()
                    && v["step_index"].as_i64() > self.last_step =>
            {
                self.waking = false;
                let step = v["step_index"].as_i64().unwrap_or_default();
                vec![
                    Event::MessageDone {
                        message: format!("{conv}:{step}"),
                        text: content.to_string(),
                        parent: None,
                    },
                    Event::TurnDone {
                        ok: true,
                        message: None,
                    },
                ]
            }
            _ => Vec::new(),
        }
    }

    fn started(&mut self, conv: &str, v: &Value, content: &str) -> Vec<Event> {
        let Some(id) = after(content, RUNS_AS) else {
            return Vec::new();
        };
        if self.live.contains_key(&id) {
            return Vec::new();
        }
        let call = format!("{conv}:{}", v["step_index"]);
        let command = after(content, DESCRIBED).unwrap_or_default();
        let output = after(content, LOGS_AT).and_then(|uri| followed_path(&uri));
        self.live.insert(id.clone(), call.clone());
        vec![Event::ShellStarted {
            id,
            call,
            description: command.clone(),
            command,
            output,
            stop: false,
            pid: None,
            since: None,
        }]
    }

    /// A system message: a daemon's end, when it is from one fuxx knows (`sender=<task id>`).
    fn ended(&mut self, content: &str) -> Vec<Event> {
        let Some(sender) = content
            .split_whitespace()
            .find_map(|w| w.strip_prefix("sender="))
        else {
            return Vec::new();
        };
        let Some(call) = self.live.remove(sender) else {
            return Vec::new();
        };
        let code: Option<i32> =
            after(content, EXITED).and_then(|c| c.trim_end_matches('.').parse().ok());
        let ok = code.is_none_or(|c| c == 0);
        self.waking = !self.in_turn;
        vec![
            Event::ShellEnded {
                id: sender.to_string(),
                end: if ok { ShellEnd::Done } else { ShellEnd::Failed },
                output: None,
            },
            // stdout never says the step ended.
            Event::ToolFinished {
                id: call,
                ok,
                summary: String::new(),
                output: None,
            },
        ]
    }
}

/// The rest of the line after `marker`, trimmed.
fn after(text: &str, marker: &str) -> Option<String> {
    let rest = &text[text.find(marker)? + marker.len()..];
    Some(rest.lines().next()?.trim().to_string()).filter(|s| !s.is_empty())
}

#[cfg(test)]
#[path = "shells_tests.rs"]
mod tests;
