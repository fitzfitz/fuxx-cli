//! Subagents (`subagent_update`, `session_message`): a lane per child session — its start, the task the main agent
//! gave it (once), its reply, its end, and a resume when it works again. Owns: each lane's state. Must not: know
//! which tool call started a lane (an agent's profile may say, Tasks 5–6).

use super::client::AcpClient;
use super::lifecycle::Phase;
use crate::event::{AcpEvent, StopReason};
use crate::ids::SessionId;
use crate::profiles::LaneRef;
use crate::wire::drafts::{WireSessionMessage, WireSubagent};
use crate::wire::updates::WireToolCall;

/// What fuxx has said of one lane so far.
#[derive(Debug, Default)]
pub(super) struct Lane {
    started: bool,
    ended: bool,
    tasked: bool,
}

impl AcpClient {
    pub(super) fn on_subagent(&mut self, wire: WireSubagent, events: &mut Vec<AcpEvent>) {
        let lane_id = wire.session_id.clone();
        let stop = wire
            .state
            .as_ref()
            .and_then(|s| match (s.state.as_str(), &s.stop_reason) {
                (_, Some(reason)) => Some(StopReason::parse(reason)),
                ("ended", None) => Some(StopReason::EndTurn),
                _ => None,
            });
        let lane = self.lanes.entry(lane_id.clone()).or_default();
        if !lane.started {
            lane.started = true;
            events.push(AcpEvent::SubagentStarted {
                lane: lane_id.clone(),
                title: wire.title.clone().unwrap_or_default(),
                kind: wire.description.clone().unwrap_or_default(),
                cancel: wire.can_cancel(),
            });
        }
        match stop {
            Some(stop) if !lane.ended => {
                lane.ended = true;
                events.push(AcpEvent::SubagentEnded {
                    lane: lane_id,
                    stop,
                });
            }
            None if lane.ended && wire.state.is_some() => {
                lane.ended = false;
                events.push(AcpEvent::SubagentResumed { lane: lane_id });
            }
            _ => {}
        }
    }

    pub(super) fn on_session_message(
        &mut self,
        wire: WireSessionMessage,
        events: &mut Vec<AcpEvent>,
    ) {
        let Phase::Ready(main) = &self.phase else {
            return;
        };
        let to_child = &wire.sender_session_id == main && &wire.recipient_session_id != main;
        let from_child = &wire.recipient_session_id == main && &wire.sender_session_id != main;
        if to_child {
            // The message that gave a child its task names it (an agent's tool call: `LaneRef::Call`).
            if let Some(message) = &wire.message_id {
                self.lane_by_call
                    .insert(message.clone(), wire.recipient_session_id.clone());
            }
            let lane = self
                .lanes
                .entry(wire.recipient_session_id.clone())
                .or_default();
            if !lane.tasked {
                lane.tasked = true;
                events.push(AcpEvent::SubagentTask {
                    lane: wire.recipient_session_id.clone(),
                    text: wire.text(),
                });
            }
        } else if from_child {
            events.push(AcpEvent::SubagentReply {
                lane: wire.sender_session_id.clone(),
                text: wire.text(),
            });
        }
    }

    /// The lane a tool call runs in, as the agent's profile says; a lane named for the first time starts here.
    pub(super) fn tool_lane(
        &mut self,
        wire: &WireToolCall,
        events: &mut Vec<AcpEvent>,
    ) -> Option<SessionId> {
        match self.profile().tool_lane(&wire.tool_call_id, wire.meta())? {
            LaneRef::Call(call) => self.lane_by_call.get(&call).cloned(),
            LaneRef::Session(lane) => {
                let known = self.lanes.entry(lane.clone()).or_default();
                if !known.started {
                    known.started = true;
                    events.push(AcpEvent::SubagentStarted {
                        lane: lane.clone(),
                        title: "Subagent".into(),
                        kind: String::new(),
                        cancel: false,
                    });
                }
                Some(lane)
            }
        }
    }
}
