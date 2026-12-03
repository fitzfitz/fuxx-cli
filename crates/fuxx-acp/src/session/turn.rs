//! The reply and the thinking being written: chunks become deltas under one message id, and a message is done when
//! another starts, a turn ends or the session opens. Owns: message ids (the agent's, else fuxx's own `m<n>` / `t<n>`).
//! Must not: know JSON-RPC.

use crate::event::AcpEvent;

#[derive(Debug, Default)]
pub(super) struct Messages {
    /// The reply being written: its id and its text so far.
    reply: Option<(String, String)>,
    /// The thinking being written: its id.
    thought: Option<String>,
    /// Ids fuxx made so far.
    made: u64,
}

impl Messages {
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
            out.push(AcpEvent::MessageDone { message, text });
        }
        self.thought = None;
    }

    fn fresh(&mut self, prefix: &str) -> String {
        self.made += 1;
        format!("{prefix}{}", self.made)
    }
}
