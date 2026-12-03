//! The reply and the thinking being written: chunks become deltas under one message id, and a message is done when
//! another starts, a turn ends or the session opens. Owns: message ids (the agent's, else fuxx's own `m<n>` / `t<n>`).
//! Must not: know JSON-RPC.

use crate::event::AcpEvent;
use crate::ids::SessionId;

#[derive(Debug, Default)]
pub(super) struct Messages {
    /// The reply being written: its id and its text so far.
    reply: Option<(String, String)>,
    /// The thinking being written: its id.
    thought: Option<String>,
    /// Ids fuxx made so far.
    made: u64,
    /// The subagent lane these messages are of; None: the main agent's.
    lane: Option<SessionId>,
}

impl Messages {
    /// The messages of subagent `lane` (its own session).
    pub(super) fn of_lane(lane: SessionId) -> Self {
        Messages {
            lane: Some(lane),
            ..Messages::default()
        }
    }

    /// More of a reply; `id` the agent's message id, when it names messages.
    pub(super) fn reply_chunk(&mut self, id: Option<String>, text: &str, out: &mut Vec<AcpEvent>) {
        self.thought = None;
        let other_message = matches!((&self.reply, &id), (Some((now, _)), Some(new)) if now != new);
        if other_message {
            self.close(out);
        }
        if self.reply.is_none() {
            let id = id.unwrap_or_else(|| self.fresh("m"));
            self.reply = Some((id, String::new()));
        }
        if let Some((message, so_far)) = self.reply.as_mut() {
            so_far.push_str(text);
            out.push(AcpEvent::TextDelta {
                message: message.clone(),
                text: text.to_string(),
                lane: self.lane.clone(),
            });
        }
    }

    /// More thinking.
    pub(super) fn thought_chunk(&mut self, text: &str, out: &mut Vec<AcpEvent>) {
        let message = match &self.thought {
            Some(id) => id.clone(),
            None => {
                let id = self.fresh("t");
                self.thought = Some(id.clone());
                id
            }
        };
        out.push(AcpEvent::Thought {
            message,
            text: text.to_string(),
        });
    }

    /// The reply being written is done (if any); the next chunk starts a new message.
    pub(super) fn close(&mut self, out: &mut Vec<AcpEvent>) {
        if let Some((message, text)) = self.reply.take() {
            out.push(AcpEvent::MessageDone {
                message,
                text,
                lane: self.lane.clone(),
            });
        }
        self.thought = None;
    }

    fn fresh(&mut self, prefix: &str) -> String {
        self.made += 1;
        format!("{prefix}{}", self.made)
    }
}
