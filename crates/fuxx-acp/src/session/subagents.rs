//! Subagents (`subagent_update`, `session_message`): a lane per child session — its start, the task the main agent
//! gave it (once), its reply, its end, and a resume when it works again. Owns: each lane's state. Must not: know
//! which tool call started a lane (an agent's profile may say, Tasks 5–6).

use super::client::AcpClient;
use super::lifecycle::Phase;
use crate::event::{AcpEvent, StopReason};
use crate::wire::drafts::{WireSessionMessage, WireSubagent};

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
}
