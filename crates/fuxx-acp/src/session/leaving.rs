//! The session a fresh one replaces (`/new`, `/clear`): closed, so the agent ends what it runs for it (Claude's own
//! process and its MCP servers), once no command it started runs any more. Owns: which sessions wait to be closed, and
//! which are. Must not: read an agent's own messages (its profile does).

use super::client::AcpClient;
use super::lifecycle::Pending;
use crate::event::Output;
use crate::ids::SessionId;
use crate::wire::types;
use serde_json::Value;
use std::collections::HashSet;

/// The sessions with a command running, and the ones left behind.
#[derive(Debug, Default)]
pub(super) struct Leaving {
    /// The agent's last word on each: a command runs in its background (`AcpProfile::commands_run`).
    running: HashSet<SessionId>,
    /// Replaced while a command ran: closed once it ends.
    waiting: HashSet<SessionId>,
    closed: HashSet<SessionId>,
}

impl Leaving {
    /// Whether `session` was closed: what it still says is no one's.
    pub(super) fn closed(&self, session: &SessionId) -> bool {
        self.closed.contains(session)
    }
}

impl AcpClient {
    /// `session` is being replaced: closed now, or once its commands end (closing it would end them), when it has
    /// processes of its own and the agent can close it.
    pub(super) fn leave(&mut self, session: SessionId, o: &mut Output) {
        if !self.profile().process_per_session() || self.caps.session_capabilities.close.is_none() {
            return;
        }
        if self.leaving.running.contains(&session) {
            self.leaving.waiting.insert(session);
        } else {
            self.close(session, o);
        }
    }

    /// The agent's own `message` in `session`: it may say that a command runs there, or that none does any more.
    pub(super) fn note_commands(&mut self, session: SessionId, message: &Value, o: &mut Output) {
        match self.profile().commands_run(message) {
            Some(true) => {
                self.leaving.running.insert(session);
            }
            Some(false) => {
                self.leaving.running.remove(&session);
                if self.leaving.waiting.remove(&session) {
                    self.close(session, o);
                }
            }
            None => {}
        }
    }

    fn close(&mut self, session: SessionId, o: &mut Output) {
        let params = types::close_session(&session);
        self.request(Pending::Close, "session/close", params, o);
        self.leaving.closed.insert(session);
    }
}
