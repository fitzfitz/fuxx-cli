//! The adapter's open asks (a permission, or a question with its form) and its subagent lanes (shown once their
//! task is known). Owns: `Ask`, `Lane`. Must not: build events other than a lane's start.

use super::adapter::AcpTranslator;
use crate::providers::{Event, LaneControls};
use fuxx_acp::{FormQuestion, RpcId};

/// An open ask: a permission, or a question with its form.
pub(super) enum Ask {
    Permission(RpcId),
    Question(RpcId, Vec<FormQuestion>),
}

/// A subagent fuxx knows of: its words, whether it can be stopped, whether its lane is shown yet.
pub(super) struct Lane {
    pub(super) title: String,
    pub(super) kind: String,
    pub(super) cancel: bool,
    pub(super) shown: bool,
}

impl Lane {
    /// A subagent the agent just started: not shown until its task is known.
    pub(super) fn new(title: String, kind: String, cancel: bool) -> Self {
        Lane {
            title,
            kind,
            cancel,
            shown: false,
        }
    }
}

/// An ACP lane's controls, at its start and each resume: stopped alone when the agent says it can be (`cancel`); its
/// own session, with no call of Main's standing for it.
pub(super) fn lane_controls(cancel: bool) -> LaneControls {
    LaneControls {
        stop: cancel,
        without_call: true,
        ..LaneControls::default()
    }
}

impl AcpTranslator {
    /// Permission `id`'s request, taken (a question's id names none).
    pub(super) fn permission(&mut self, id: &str) -> Option<RpcId> {
        match self.asks.remove(id)? {
            Ask::Permission(ask) => Some(ask),
            question @ Ask::Question(..) => {
                self.asks.insert(id.to_string(), question);
                None
            }
        }
    }

    /// Lane `lane` shown, with its `task`, the first time (None after, or for a lane never started).
    pub(super) fn show_lane(&mut self, lane: &str, task: String) -> Option<Event> {
        let l = self.lanes.get_mut(lane).filter(|l| !l.shown)?;
        l.shown = true;
        Some(Event::SubagentStarted {
            id: lane.to_string(),
            parent: None,
            label: l.title.clone(),
            kind: l.kind.clone(),
            task,
            model: None,
            controls: lane_controls(l.cancel),
        })
    }
}
