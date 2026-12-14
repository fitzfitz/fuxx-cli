//! Subagents (`subagent_update`, `session_message`): a lane per child session — its start, the task the main agent
//! gave it (once), its reply, its end, and a resume when it works again. Owns: each lane's state. Must not: know
//! which tool call started a lane (an agent's profile may say, Tasks 5–6).

use super::client::AcpClient;
use super::lifecycle::Phase;
use crate::event::{AcpEvent, Output, StopReason};
use crate::ids::SessionId;
use crate::profiles::LaneRef;
use crate::wire::drafts::{WireSessionMessage, WireSubagent};
use crate::wire::rpc::Outgoing;
use crate::wire::types;
use crate::wire::updates::WireToolCall;

/// What fuxx has said of one lane so far.
#[derive(Debug, Default)]
pub(super) struct Lane {
    pub(super) started: bool,
    pub(super) ended: bool,
    pub(super) tasked: bool,
    /// Named only by its tool calls (no subagent updates): it ends with the main turn.
    pub(super) by_calls: bool,
}

impl AcpClient {
    /// The old conversation's subagents still running (their own sessions) are stopped before a fresh one (M11ay
    /// `/new`): none works on out of sight.
    pub(super) fn stop_running_lanes(&mut self, o: &mut Output) {
        let mut running: Vec<SessionId> = self
            .lanes
            .iter()
            .filter(|(_, lane)| lane.started && !lane.ended && !lane.by_calls)
            .map(|(id, _)| id.clone())
            .collect();
        running.sort_by(|a, b| a.0.cmp(&b.0));
        for lane in running {
            o.lines.push(Outgoing::notification(
                "session/cancel",
                types::cancel(&lane),
            ));
            o.events.push(AcpEvent::SubagentEnded {
                lane,
                stop: StopReason::Cancelled,
            });
        }
    }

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
                if let Some(messages) = self.lane_messages.get_mut(&lane_id) {
                    messages.close(events);
                }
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
                    known.by_calls = true;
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

    /// The main turn ended: so did every lane named only by its tool calls (nothing else would end it).
    pub(super) fn end_lanes_by_calls(&mut self, events: &mut Vec<AcpEvent>) {
        let mut ending: Vec<&SessionId> = self
            .lanes
            .iter()
            .filter(|(_, lane)| lane.by_calls && lane.started && !lane.ended)
            .map(|(id, _)| id)
            .collect();
        ending.sort_by(|a, b| a.0.cmp(&b.0));
        let ending: Vec<SessionId> = ending.into_iter().cloned().collect();
        for id in ending {
            if let Some(lane) = self.lanes.get_mut(&id) {
                lane.ended = true;
            }
            events.push(AcpEvent::SubagentEnded {
                lane: id,
                stop: StopReason::EndTurn,
            });
        }
    }
}
