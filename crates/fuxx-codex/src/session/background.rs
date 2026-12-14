//! Codex's background terminals (M11bj, Codex 0.174.0): a command item still `inProgress` when its turn completes
//! keeps running — a shell named by its `processId`, which ■ stops with the experimental
//! `thread/backgroundTerminals/terminate`. Its pushed output (`item/commandExecution/outputDelta`) gives its last line;
//! its own later `item/completed` ends it (`failed` with exit code -1 after a terminate). Owns: each command item's
//! process and the shells they became.

use super::{CodexClient, Pending, Phase};
use fuxx_acp::{AcpEvent, Output, RpcId, SessionId, ShellEnd, ToolCall};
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
    /// The thread each process runs in, when not the main one (a subagent's: ■ names it).
    threads: HashMap<String, String>,
    /// Each terminate asked, by its request: the process it names (a refusal stops nothing).
    asked: HashMap<RpcId, String>,
}

impl Terminals {
    /// An item started (in subagent `lane`'s thread, else the main one): a command's process is kept.
    pub(super) fn started(&mut self, item: &Value, lane: Option<&SessionId>) {
        if item["type"] == "commandExecution"
            && let (Some(id), Some(process)) = (item["id"].as_str(), process_of(item))
        {
            if let Some(lane) = lane {
                self.threads.insert(process.clone(), lane.0.clone());
            }
            self.processes.insert(id.to_string(), process);
        }
    }

    /// Codex answered terminate request `id`: refused, the shell runs on (its end reads as it ends).
    pub(super) fn answered(&mut self, id: &RpcId, refused: bool) {
        if let Some(process) = self.asked.remove(id)
            && refused
        {
            self.stopping.remove(&process);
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

    /// ■ on shell `id` (its process): Codex terminates it in its own thread; its end comes as the item's own.
    pub(super) fn stop_shell(&mut self, id: &str, o: &mut Output) {
        let Phase::Ready(main) = &self.phase else {
            return;
        };
        if !self.terminals.shells.values().any(|p| p == id) {
            return;
        }
        let thread = self.terminals.threads.get(id).unwrap_or(main);
        let params = json!({"threadId": thread, "processId": id});
        let (rpc, line) = self
            .out
            .request("thread/backgroundTerminals/terminate", params);
        self.pending.insert(rpc.clone(), Pending::Terminate);
        self.terminals.asked.insert(rpc, id.to_string());
        self.terminals.stopping.insert(id.to_string());
        o.lines.push(line);
    }
}
