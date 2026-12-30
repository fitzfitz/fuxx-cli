//! What Codex reports as a turn runs: its items (messages, reasoning, commands, file changes), the plan, usage, the
//! turn's end; and a resumed thread's earlier turns. Owns: notifications → events. Must not: answer asks.

use super::{CodexClient, tool_asks};
use crate::menus;
use fuxx_acp::{
    AcpEvent, CompactionState, Output, PlanEntry, PlanState, SessionId, StopReason, ToolCall,
    ToolCallId, ToolContent, ToolKind,
};
use serde_json::Value;
use std::path::PathBuf;

pub(super) fn text(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// A call known only by its id.
pub(super) fn empty_call(id: &str) -> ToolCall {
    ToolCall {
        id: ToolCallId(id.to_string()),
        title: String::new(),
        kind: ToolKind::Other(String::new()),
        content: Vec::new(),
        locations: Vec::new(),
        raw_input: None,
        input_pending: false,
        parent: None,
    }
}

/// A command (an item, or an approval's params): titled by what it runs, not by the shell around it.
pub(super) fn command_call(id: &str, v: &Value) -> ToolCall {
    let command = text(v, "command");
    let actions = v["commandActions"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let title = match actions {
        [one] if one["command"].is_string() => text(one, "command"),
        _ => unwrap_shell(&command),
    };
    ToolCall {
        title,
        kind: ToolKind::Execute,
        raw_input: (!command.is_empty()).then_some(command),
        ..empty_call(id)
    }
}

/// `/bin/zsh -lc 'cat calc.py'` → `cat calc.py`.
fn unwrap_shell(command: &str) -> String {
    let inner = command
        .split_once(" -lc ")
        .or_else(|| command.split_once(" -c "))
        .map_or(command, |(_, rest)| rest)
        .trim();
    let quoted = inner.len() >= 2
        && ((inner.starts_with('\'') && inner.ends_with('\''))
            || (inner.starts_with('"') && inner.ends_with('"')));
    match quoted {
        true => inner[1..inner.len() - 1].to_string(),
        false => inner.to_string(),
    }
}

/// A file change: each changed file a location, its unified diff the content (Codex gives hunks, not whole texts).
fn file_change(item: &Value) -> ToolCall {
    let changes = item["changes"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let locations: Vec<PathBuf> = changes
        .iter()
        .map(|c| PathBuf::from(text(c, "path")))
        .collect();
    let names: Vec<String> = locations
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    ToolCall {
        title: format!("Edit {}", names.join(", ")),
        kind: ToolKind::Edit,
        content: changes
            .iter()
            .map(|c| ToolContent::Text(text(c, "diff")))
            .collect(),
        locations,
        ..empty_call(&text(item, "id"))
    }
}

/// A user message's words.
fn user_words(item: &Value) -> String {
    item["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["type"] == "text")
        .map(|c| text(c, "text"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A resumed thread's earlier turns: your messages and Codex's replies, before the session starts.
pub(super) fn replay(thread: &Value, events: &mut Vec<AcpEvent>) {
    let turns = thread["turns"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    for item in turns
        .iter()
        .flat_map(|t| t["items"].as_array().into_iter().flatten())
    {
        match item["type"].as_str() {
            Some("userMessage") => events.push(AcpEvent::PastUser {
                text: user_words(item),
                id: None,
            }),
            Some("agentMessage") => {
                let (message, words) = (text(item, "id"), text(item, "text"));
                events.push(AcpEvent::TextDelta {
                    message: message.clone(),
                    text: words.clone(),
                    lane: None,
                });
                events.push(AcpEvent::MessageDone {
                    message,
                    text: words,
                    lane: None,
                });
            }
            Some("contextCompaction") => events.push(compaction(item, CompactionState::Done)),
            _ => {}
        }
    }
}

/// Codex's compaction step (the compaction chore, 2026-12-05) as the event.
fn compaction(item: &Value, state: CompactionState) -> AcpEvent {
    AcpEvent::Compaction {
        id: text(item, "id"),
        state,
    }
}

fn plan(params: &Value) -> Vec<PlanEntry> {
    params["plan"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| PlanEntry {
            text: text(s, "step"),
            state: match s["status"].as_str() {
                Some("inProgress") => PlanState::Active,
                Some("completed") => PlanState::Done,
                _ => PlanState::Pending,
            },
        })
        .collect()
}

impl CodexClient {
    /// Codex tells fuxx something.
    pub(super) fn notified(&mut self, method: &str, params: &Value, o: &mut Output) {
        // A subagent's own thread (M11bj): its steps go to its lane; its turn is never the main one.
        if self.child_notified(method, params, o) {
            return;
        }
        let item = &params["item"];
        match method {
            "item/agentMessage/delta" => o.events.push(AcpEvent::TextDelta {
                message: text(params, "itemId"),
                text: text(params, "delta"),
                lane: None,
            }),
            "item/reasoning/summaryTextDelta" | "item/reasoning/textDelta" => {
                o.events.push(AcpEvent::Thought {
                    message: text(params, "itemId"),
                    text: text(params, "delta"),
                });
            }
            "item/started" => self.started(item, None, o),
            "item/completed" => self.completed(item, None, o),
            "item/commandExecution/outputDelta" => self.output_delta(params, o),
            "turn/plan/updated" => o.events.push(AcpEvent::Plan(plan(params))),
            "thread/tokenUsage/updated" => {
                let usage = &params["tokenUsage"];
                let used = usage["last"]["totalTokens"]
                    .as_u64()
                    .or_else(|| usage["total"]["totalTokens"].as_u64());
                if let (Some(used), Some(size)) = (used, usage["modelContextWindow"].as_u64()) {
                    o.events.push(AcpEvent::Usage {
                        used,
                        size,
                        cost: None,
                    });
                }
            }
            "account/rateLimits/updated" => o.events.extend(
                menus::rate_windows(params)
                    .into_iter()
                    .map(AcpEvent::RateLimit),
            ),
            "serverRequest/resolved" => {
                if let Ok(id) = serde_json::from_value(params["requestId"].clone()) {
                    self.asks.remove(&id);
                }
            }
            "error" if params["willRetry"] != true => {
                self.turn_error = Some(text(&params["error"], "message"));
            }
            "turn/completed" => self.turn_completed(&params["turn"], o),
            // A turn fuxx didn't start with `turn/start` (a compaction's): its id, so Stop can reach it.
            "turn/started" if self.running && self.turn.is_none() => {
                self.turn = params["turn"]["id"].as_str().map(String::from);
                if std::mem::take(&mut self.stop_asked) {
                    self.interrupt(o);
                }
            }
            _ => {}
        }
    }

    /// An item starts, in the main thread or (`lane`) a subagent's.
    pub(super) fn started(&mut self, item: &Value, lane: Option<&SessionId>, o: &mut Output) {
        let mut call = match item["type"].as_str() {
            Some("contextCompaction") => {
                return o.events.push(compaction(item, CompactionState::Running));
            }
            Some("subAgentActivity") => return self.sub_agent(item, o),
            Some("commandExecution") => command_call(&text(item, "id"), item),
            Some("fileChange") => file_change(item),
            Some("mcpToolCall") => tool_asks::tool_call(item),
            _ => return,
        };
        call.parent = lane.cloned();
        self.terminals.started(item, lane);
        self.tools.insert(call.id.0.clone(), call.clone());
        o.events.push(AcpEvent::ToolStarted(call));
    }

    /// An item ends, in the main thread or (`lane`) a subagent's.
    pub(super) fn completed(&mut self, item: &Value, lane: Option<&SessionId>, o: &mut Output) {
        let id = text(item, "id");
        match item["type"].as_str() {
            Some("contextCompaction") => o.events.push(compaction(item, CompactionState::Done)),
            Some("agentMessage") => o.events.push(AcpEvent::MessageDone {
                message: id,
                text: text(item, "text"),
                lane: lane.cloned(),
            }),
            Some("commandExecution" | "fileChange") => {
                self.tools.remove(&id);
                let exit_ok = item["exitCode"].as_i64().is_none_or(|c| c == 0);
                let ok = item["status"] == "completed" && exit_ok;
                o.events.push(AcpEvent::ToolFinished {
                    id: ToolCallId(id.clone()),
                    ok,
                    output: item["aggregatedOutput"].as_str().map(String::from),
                });
                o.events.extend(self.terminals.ended(&id, ok));
            }
            Some("mcpToolCall") => {
                self.tools.remove(&id);
                o.events.push(AcpEvent::ToolFinished {
                    id: ToolCallId(id),
                    ok: item["status"] == "completed",
                    output: tool_asks::said(item),
                });
            }
            _ => {}
        }
    }

    fn turn_completed(&mut self, turn: &Value, o: &mut Output) {
        // A command still running as its turn ends runs on in the background (M11bj).
        o.events.extend(self.terminals.outlive(&self.tools));
        let error = self.turn_error.take();
        self.end_turn();
        let event = match turn["status"].as_str() {
            Some("interrupted") => AcpEvent::TurnDone {
                stop: StopReason::Cancelled,
            },
            Some("failed") => AcpEvent::TurnFailed(
                turn["error"]["message"]
                    .as_str()
                    .map(String::from)
                    .or(error)
                    .unwrap_or_else(|| "Codex's turn failed".into()),
            ),
            _ => AcpEvent::TurnDone {
                stop: StopReason::EndTurn,
            },
        };
        o.events.push(event);
        self.flush(o);
    }
}
