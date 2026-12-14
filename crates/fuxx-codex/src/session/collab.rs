//! Codex's subagents (M11bj, Codex 0.174.0): a `subAgentActivity` item on the main thread starts (`kind: started`) or
//! ends (`completed`) a lane named by the child's thread (`agentThreadId`, titled by the last part of its
//! `agentPath`), and the child thread's own notifications come on the same stream: its items go under its lane, and
//! its turn and thread events are its own, never the main turn's. Owns: nothing of its own. Must not: answer asks.

use super::items::text;
use super::{CodexClient, Phase};
use fuxx_acp::{AcpEvent, Output, SessionId, StopReason};
use serde_json::Value;

impl CodexClient {
    /// A notification of a thread other than the main one: a subagent's. True when it was one (and was read).
    pub(super) fn child_notified(&mut self, method: &str, params: &Value, o: &mut Output) -> bool {
        let Phase::Ready(main) = &self.phase else {
            return false;
        };
        let Some(thread) = params["threadId"].as_str().filter(|t| t != main) else {
            return false;
        };
        // Only its own turn, items and errors are its alone; the rest (a resolved request) is the client's.
        let own = ["item/", "turn/", "thread/"]
            .iter()
            .any(|p| method.starts_with(p))
            || method == "error";
        if !own {
            return false;
        }
        let lane = SessionId(thread.to_string());
        match method {
            "item/started" => self.started(&params["item"], Some(&lane), o),
            "item/completed" => self.completed(&params["item"], Some(&lane), o),
            "item/agentMessage/delta" => o.events.push(AcpEvent::TextDelta {
                message: text(params, "itemId"),
                text: text(params, "delta"),
                lane: Some(lane),
            }),
            // Its turn, status, servers and hooks: the main turn's are not touched.
            _ => {}
        }
        true
    }

    /// A `subAgentActivity` item (read at its start): the lane starts or ends.
    pub(super) fn sub_agent(&mut self, item: &Value, o: &mut Output) {
        let Some(thread) = item["agentThreadId"].as_str() else {
            return;
        };
        let lane = SessionId(thread.to_string());
        match item["kind"].as_str() {
            Some("started") => {
                let path = item["agentPath"].as_str().unwrap_or_default();
                let title = path.rsplit('/').next().unwrap_or(path);
                o.events.push(AcpEvent::SubagentStarted {
                    lane: lane.clone(),
                    title: if title.is_empty() {
                        "Subagent".into()
                    } else {
                        title.to_string()
                    },
                    kind: String::new(),
                    cancel: false,
                });
                // Codex says no task: the lane shows with none.
                o.events.push(AcpEvent::SubagentTask {
                    lane,
                    text: String::new(),
                });
            }
            Some("completed") => o.events.push(AcpEvent::SubagentEnded {
                lane,
                stop: StopReason::EndTurn,
            }),
            _ => {}
        }
    }
}
