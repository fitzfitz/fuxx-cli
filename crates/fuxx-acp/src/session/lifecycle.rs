//! Opening the session: `initialize`, then `session/load` (a resume the agent can take) or `session/new`. A resume
//! that can't happen starts a new conversation and says so. Owns: the phases. Must not: run turns.

use super::client::AcpClient;
use crate::error::AcpError;
use crate::event::{AcpEvent, Output};
use crate::ids::SessionId;
use crate::wire::types::{self, InitializeResult, NewSessionResult};
use serde_json::Value;

/// The notice when a resume can't happen.
pub(super) const RESUME_NOTICE: &str = "Couldn't resume — started a new conversation";

/// Where the session is.
#[derive(Debug)]
pub(super) enum Phase {
    Initializing,
    Opening,
    Ready(SessionId),
    Failed,
}

/// What a request of fuxx's was, to read its answer.
#[derive(Clone, Copy, Debug)]
pub(super) enum Pending {
    Initialize,
    Load,
    New,
    Prompt,
}

impl AcpClient {
    pub(super) fn on_initialized(&mut self, result: Result<Value, AcpError>, o: &mut Output) {
        let init = match result.and_then(types::read::<InitializeResult>) {
            Ok(init) => init,
            Err(e) => return self.fail(e, o),
        };
        self.caps = init.agent_capabilities;
        self.phase = Phase::Opening;
        match self.opts.resume.clone() {
            Some(session) if self.caps.load_session => {
                let params = types::load_session(&session, &self.opts.cwd);
                self.request(Pending::Load, "session/load", params, o);
            }
            Some(_) => {
                o.events.push(AcpEvent::Notice(RESUME_NOTICE.into()));
                self.open_new(o);
            }
            None => self.open_new(o),
        }
    }

    pub(super) fn on_loaded(&mut self, result: Result<Value, AcpError>, o: &mut Output) {
        match (result, self.opts.resume.clone()) {
            (Ok(_), Some(session)) => self.ready(session, o),
            _ => {
                o.events.push(AcpEvent::Notice(RESUME_NOTICE.into()));
                self.open_new(o);
            }
        }
    }

    pub(super) fn on_new(&mut self, result: Result<Value, AcpError>, o: &mut Output) {
        match result.and_then(types::read::<NewSessionResult>) {
            Ok(new) => self.ready(new.session_id, o),
            Err(e) => self.fail(e, o),
        }
    }

    fn open_new(&mut self, o: &mut Output) {
        let params = types::new_session(&self.opts.cwd);
        self.request(Pending::New, "session/new", params, o);
    }

    /// The session is open: a load's replayed reply ends here, and held messages go.
    fn ready(&mut self, session: SessionId, o: &mut Output) {
        self.messages.close(&mut o.events);
        o.events.push(AcpEvent::Started {
            session: session.clone(),
            model: None,
        });
        self.phase = Phase::Ready(session);
        self.flush(o);
    }

    fn fail(&mut self, e: AcpError, o: &mut Output) {
        self.phase = Phase::Failed;
        o.events.push(AcpEvent::Error(e.to_string()));
    }
}
