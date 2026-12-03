//! The client: the crate's state machine. Agent lines in (`on_line`), your actions in (`act`); events and lines out.
//! Dispatches answers to the request they answer, updates to the conversation, and the agent's own requests (an
//! unknown one is refused at once, so the agent never waits). Holds messages until the session is open and no turn
//! runs. Owns: pending requests, the held queue, the running turn. Must not: do I/O.

use super::lifecycle::{Pending, Phase};
use super::turn::Messages;
use crate::error::AcpError;
use crate::event::{AcpAction, AcpEvent, ImageBlock, Output, StopReason};
use crate::ids::{RpcId, SessionId};
use crate::profiles::AcpProfile;
use crate::wire::rpc::{self, Incoming, Outgoing};
use crate::wire::types::{
    self, AgentCapabilities, PromptResult, SessionNotification, SessionUpdate,
};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

/// How to open the session.
#[derive(Clone, Debug)]
pub struct OpenOptions {
    /// The conversation's folder (absolute).
    pub cwd: PathBuf,
    /// The session to resume, if any.
    pub resume: Option<SessionId>,
    /// fuxx's version, for `clientInfo`.
    pub client_version: String,
}

/// One ACP conversation, sans-IO.
pub struct AcpClient {
    profile: &'static dyn AcpProfile,
    pub(super) opts: OpenOptions,
    pub(super) phase: Phase,
    pub(super) caps: AgentCapabilities,
    pub(super) messages: Messages,
    out: Outgoing,
    pending: HashMap<RpcId, Pending>,
    held: VecDeque<(String, Vec<ImageBlock>)>,
    /// The running turn's prompt request.
    turn: Option<RpcId>,
}

impl AcpClient {
    pub fn new(profile: &'static dyn AcpProfile, opts: OpenOptions) -> Self {
        AcpClient {
            profile,
            opts,
            phase: Phase::Initializing,
            caps: AgentCapabilities::default(),
            messages: Messages::default(),
            out: Outgoing::default(),
            pending: HashMap::new(),
            held: VecDeque::new(),
            turn: None,
        }
    }

    /// The agent this client talks to.
    pub fn profile(&self) -> &'static dyn AcpProfile {
        self.profile
    }

    /// The first lines to write: `initialize`.
    pub fn hello(&mut self) -> Vec<String> {
        let mut o = Output::default();
        let params = types::initialize(&self.opts.client_version);
        self.request(Pending::Initialize, "initialize", params, &mut o);
        o.lines
    }

    /// One line of the agent's stdout.
    pub fn on_line(&mut self, line: &str) -> Output {
        let mut o = Output::default();
        match rpc::parse(line) {
            Some(Incoming::Response { id, result }) => self.on_response(&id, result, &mut o),
            Some(Incoming::Request { id, method, .. }) => {
                o.lines
                    .push(Outgoing::error(&id, &AcpError::UnknownMethod(method)));
            }
            Some(Incoming::Notification { method, params }) if method == "session/update" => {
                self.on_update(params, &mut o);
            }
            // Other notifications (the account's status among them) are not fuxx's to show.
            Some(Incoming::Notification { .. }) | None => {}
        }
        o
    }

    /// One thing you do.
    pub fn act(&mut self, action: AcpAction) -> Output {
        let mut o = Output::default();
        match action {
            AcpAction::Send { text, images } => {
                self.held.push_back((text, images));
                self.flush(&mut o);
            }
            AcpAction::Interrupt => {
                if let (Some(_), Phase::Ready(session)) = (&self.turn, &self.phase) {
                    o.lines.push(Outgoing::notification(
                        "session/cancel",
                        types::cancel(session),
                    ));
                }
            }
        }
        o
    }

    /// Sends a request and remembers what it was.
    pub(super) fn request(&mut self, kind: Pending, method: &str, params: Value, o: &mut Output) {
        let (id, line) = self.out.request(method, params);
        self.pending.insert(id, kind);
        o.lines.push(line);
    }

    /// Sends the next held message, when the session is open and no turn runs.
    pub(super) fn flush(&mut self, o: &mut Output) {
        let Phase::Ready(session) = &self.phase else {
            return;
        };
        if self.turn.is_some() {
            return;
        }
        let Some((text, images)) = self.held.pop_front() else {
            return;
        };
        let blocks = types::prompt_blocks(&text, &images, self.caps.prompt_capabilities.image);
        let params = types::prompt(session, blocks);
        let (id, line) = self.out.request("session/prompt", params);
        self.pending.insert(id.clone(), Pending::Prompt);
        self.turn = Some(id);
        o.lines.push(line);
    }

    fn on_response(&mut self, id: &RpcId, result: Result<Value, AcpError>, o: &mut Output) {
        match self.pending.remove(id) {
            Some(Pending::Initialize) => self.on_initialized(result, o),
            Some(Pending::Load) => self.on_loaded(result, o),
            Some(Pending::New) => self.on_new(result, o),
            Some(Pending::Prompt) => self.on_turn_end(result, o),
            None => {}
        }
    }

    fn on_turn_end(&mut self, result: Result<Value, AcpError>, o: &mut Output) {
        self.turn = None;
        self.messages.close(&mut o.events);
        o.events
            .push(match result.and_then(types::read::<PromptResult>) {
                Ok(r) => AcpEvent::TurnDone {
                    stop: StopReason::parse(&r.stop_reason),
                },
                Err(e) => AcpEvent::TurnFailed(e.to_string()),
            });
        self.flush(o);
    }

    fn on_update(&mut self, params: Value, o: &mut Output) {
        let Ok(note) = types::read::<SessionNotification>(params) else {
            return;
        };
        match note.update {
            SessionUpdate::AgentMessageChunk(chunk) => {
                if let Some(text) = chunk.content.text() {
                    self.messages
                        .reply_chunk(chunk.message_id, text, &mut o.events);
                }
            }
            SessionUpdate::AgentThoughtChunk(chunk) => {
                if let Some(text) = chunk.content.text() {
                    self.messages.thought_chunk(text, &mut o.events);
                }
            }
            SessionUpdate::UserMessageChunk {} => self.messages.close(&mut o.events),
            SessionUpdate::Other => {}
        }
    }
}
