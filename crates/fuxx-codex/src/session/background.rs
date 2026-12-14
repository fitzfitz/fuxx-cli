//! Codex's background terminals (M11bj, Codex 0.174.0): a command item still `inProgress` when its turn completes
//! keeps running — a shell named by its `processId`, which ■ stops with the experimental
//! `thread/backgroundTerminals/terminate`. Its pushed output (`item/commandExecution/outputDelta`) gives its last line;
//! its own later `item/completed` ends it (`failed` with exit code -1 after a terminate). Owns: each command item's
//! process and the shells they became.

use super::{CodexClient, Pending, Phase};
use fuxx_acp::{AcpEvent, Output, ShellEnd, ToolCall};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// Command items' processes, and which became shells.
#[derive(Debug, Default)]
pub(super) struct Terminals {
    /// Each running command item's `processId`.
    processes: HashMap<String, String>,
    /// The shells: item id → process id.
    shells: HashMap<String, String>,
    /// Shells ■ was asked to stop (by process id).
    stopping: HashSet<String>,
}

impl Terminals {
    /// An item started: a command's process is kept.
    pub(super) fn started(&mut self, item: &Value) {
        if item["type"] == "commandExecution"
            && let (Some(id), Some(process)) = (item["id"].as_str(), process_of(item))
        {
            self.processes.insert(id.to_string(), process);
        }
    }

    /// The turn completed: each command still running (`tools`) is a shell from now on.
    pub(super) fn outlive(&mut self, tools: &HashMap<String, ToolCall>) -> Vec<AcpEvent> {
        let mut out = Vec::new();
        let mut items: Vec<&String> = tools.keys().collect();
        items.sort();
        for item in items {
            let Some(process) = self.processes.get(item) else {
                continue;
            };
            if self.shells.insert(item.clone(), process.clone()).is_some() {
                continue;
            }
            let call = &tools[item];
            out.push(AcpEvent::ShellStarted {
                id: process.clone(),
                call: call.id.clone(),
                description: call.title.clone(),
                command: call.title.clone(),
                output: None,
                stop: true,
                pid: None,
            });
        }
        out
    }

    /// Item `item` ended (`ok`): its shell, if it became one, ends with it.
    pub(super) fn ended(&mut self, item: &str, ok: bool) -> Option<AcpEvent> {
        self.processes.remove(item);
        let id = self.shells.remove(item)?;
        let end = if self.stopping.remove(&id) {
            ShellEnd::Stopped
        } else if ok {
            ShellEnd::Done
        } else {
            ShellEnd::Failed
        };
        Some(AcpEvent::ShellEnded { id, end })
    }

    /// A shell's pushed output: its last line, when it says one.
    fn line(&self, item: &str, delta: &str) -> Option<AcpEvent> {
        let id = self.shells.get(item)?;
        let line = delta.lines().rev().find(|l| !l.trim().is_empty())?;
        Some(AcpEvent::ShellLine {
            id: id.clone(),
            line: line.trim_end().to_string(),
        })
    }
}

/// A command item's `processId` (a string in 0.174.0; a number reads the same).
fn process_of(item: &Value) -> Option<String> {
    match &item["processId"] {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

impl CodexClient {
    /// `item/commandExecution/outputDelta`: a shell's last line.
    pub(super) fn output_delta(&mut self, params: &Value, o: &mut Output) {
        let (Some(item), Some(delta)) = (params["itemId"].as_str(), params["delta"].as_str())
        else {
            return;
        };
        o.events.extend(self.terminals.line(item, delta));
    }

    /// ■ on shell `id` (its process): Codex terminates it; its end comes as the item's own.
    pub(super) fn stop_shell(&mut self, id: &str, o: &mut Output) {
        let Phase::Ready(thread) = &self.phase else {
            return;
        };
        if !self.terminals.shells.values().any(|p| p == id) {
            return;
        }
        let params = json!({"threadId": thread, "processId": id});
        self.terminals.stopping.insert(id.to_string());
        self.request(
            Pending::Terminate,
            "thread/backgroundTerminals/terminate",
            params,
            o,
        );
    }
}
