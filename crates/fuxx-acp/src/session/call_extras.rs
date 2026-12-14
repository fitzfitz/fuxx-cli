//! What an agent's tool call also says (M11bj), as its profile reads it: the task list a list tool carries (once the
//! call completes: a list that didn't take isn't shown), and a subagent it starts as a call of its own — a lane named
//! by the call, started with its task and ended by the call's own end. Owns: nothing of its own; it uses the client's
//! lanes. Must not: name an agent.

use super::client::AcpClient;
use crate::event::{AcpEvent, StopReason, ToolCall};
use crate::ids::SessionId;
use crate::wire::updates::ToolStatus;

impl AcpClient {
    /// Call `call` (as merged so far) is now `status`.
    pub(super) fn call_extras(
        &mut self,
        call: &ToolCall,
        status: ToolStatus,
        events: &mut Vec<AcpEvent>,
    ) {
        // A subagent's own list is its own, not the tab's.
        if status == ToolStatus::Completed
            && call.parent.is_none()
            && let Some(list) = self.profile().todo_list(call)
        {
            events.push(AcpEvent::Plan(list));
        }
        if status == ToolStatus::Completed
            && let Some(shell) = self
                .profile()
                .background_shell(call, &call.text().unwrap_or_default())
            && self.told_shells.insert(call.id.clone())
        {
            events.push(AcpEvent::ShellStarted {
                id: format!("pid-{}", shell.pid),
                call: call.id.clone(),
                description: call.title.clone(),
                command: call.title.clone(),
                output: shell.log,
                stop: false,
                pid: Some(shell.pid),
            });
        }
        self.call_lane(call, status, events);
    }

    /// A subagent the call starts: its lane, its task once, its end with the call's.
    fn call_lane(&mut self, call: &ToolCall, status: ToolStatus, events: &mut Vec<AcpEvent>) {
        let lane_id = SessionId(call.id.0.clone());
        let known = self.lanes.contains_key(&lane_id);
        let sub = self.profile().subagent_call(call);
        if !known && sub.is_none() {
            return;
        }
        let lane = self.lanes.entry(lane_id.clone()).or_default();
        if let Some(sub) = sub {
            if !lane.started {
                lane.started = true;
                // Nothing else ends it if its call never does: the main turn's end then does.
                lane.by_calls = true;
                events.push(AcpEvent::SubagentStarted {
                    lane: lane_id.clone(),
                    title: sub.title,
                    kind: String::new(),
                    cancel: false,
                });
            }
            if !lane.tasked {
                lane.tasked = true;
                events.push(AcpEvent::SubagentTask {
                    lane: lane_id.clone(),
                    text: sub.task.unwrap_or_default(),
                });
            }
        }
        let stop = match status {
            ToolStatus::Completed => StopReason::EndTurn,
            ToolStatus::Failed => StopReason::Other("It failed".into()),
            ToolStatus::Running => return,
        };
        if lane.started && !lane.ended {
            lane.ended = true;
            events.push(AcpEvent::SubagentEnded {
                lane: lane_id,
                stop,
            });
        }
    }
}
