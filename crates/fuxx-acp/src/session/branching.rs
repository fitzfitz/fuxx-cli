//! Rewind and Fork: a session opened as a branch of another (`session/fork` at a cursor), and where each of your
//! messages can be cut (`AcpEvent::Cut`). Live, a cursor comes during its message's turn; in a replay, beside its
//! message. The first message has nothing before it, so it needs none; a branch's first is cut where the branch was (the
//! agent gives it no cursor). Owns: whether the session holds a message yet, and the running prompt's tag. Must not: read what a cursor's id means (the profile does).

use super::client::AcpClient;
use super::lifecycle::{Pending, Phase};
use crate::error::AcpError;
use crate::event::{AcpEvent, Output};
use crate::ids::SessionId;
use crate::wire::Payload;
use crate::wire::types::{self, OpenResult};
use crate::wire::updates::{Chunk, WireCursor};

/// Where a branch leaves another conversation: `session` up to `cursor` (an `AcpEvent::Cut`'s; none: before its first
/// message, so with nothing of it).
#[derive(Clone, Debug, PartialEq)]
pub struct BranchAt {
    pub session: SessionId,
    pub cursor: Option<String>,
}

/// Why an agent that has no `session/fork` can't open a branch.
const CANNOT: &str = "The agent can't branch a conversation";

/// What the client keeps to say where messages are cut.
#[derive(Debug, Default)]
pub(super) struct Cuts {
    /// The session holds a message of yours: the next isn't its first.
    pub(super) heard: bool,
    /// The app's name for the message whose turn runs, until its cursor has come.
    running: Option<String>,
    /// The place this session branched off, until its first message goes.
    branched: Option<BranchAt>,
}

impl AcpClient {
    /// Open the session as a branch.
    pub(super) fn open_branch(&mut self, at: &BranchAt, o: &mut Output) {
        let Some(cursor) = &at.cursor else {
            return self.open_new(o);
        };
        if self.caps.session_capabilities.fork.is_none() {
            return self.refuse_branch(CANNOT.into(), o);
        }
        let (tools, meta) = (self.opts.tools.as_ref(), self.instructions_meta());
        let params = types::fork_session(&at.session, cursor, &self.opts.cwd, tools, meta);
        self.request(Pending::Fork, "session/fork", params, o);
    }

    pub(super) fn on_forked(&mut self, result: Result<Payload, AcpError>, o: &mut Output) {
        match result.and_then(Payload::read::<OpenResult>) {
            Ok(mut open) => match open.session_id.take() {
                Some(session) => {
                    self.cuts.heard = true;
                    self.cuts.branched = self.opts.branch.take();
                    self.ready(session, open, o);
                }
                None => self.refuse_branch(CANNOT.into(), o),
            },
            Err(e) => {
                let why = self.failure(&e);
                self.refuse_branch(why, o);
            }
        }
    }

    /// The branch can't open: said once, with nothing opened in its place. What was held is the app's to put back.
    pub(super) fn refuse_branch(&mut self, why: String, o: &mut Output) {
        self.phase = Phase::Failed(why.clone());
        self.drop_held();
        o.events.push(AcpEvent::BranchRefused(why));
    }

    /// A prompt goes out as `tag`: the session's first is cut at nothing, a branch's first where the branch was; a later
    /// one waits for its cursor.
    pub(super) fn prompt_goes(&mut self, tag: Option<String>, events: &mut Vec<AcpEvent>) {
        if let Some(at) = self.cuts.branched.take() {
            return self.cut(tag, at.session, at.cursor, events);
        }
        self.cuts.running = tag;
        if !std::mem::replace(&mut self.cuts.heard, true) {
            let first = self.cuts.running.take();
            self.cut_here(first, None, events);
        }
    }

    /// A message of yours, replayed.
    pub(super) fn past_message(&mut self, chunk: Chunk, events: &mut Vec<AcpEvent>) {
        self.messages.close(events);
        let id = chunk.message_id;
        if let Some(text) = chunk.content.text() {
            events.push(AcpEvent::PastUser {
                text: text.to_string(),
                id: id.clone(),
            });
        }
        if !std::mem::replace(&mut self.cuts.heard, true) {
            self.cut_here(id, None, events);
        }
    }

    /// A cursor a fork can end at: beside the message it names, else the running prompt's when it is before one.
    pub(super) fn on_cursor(&mut self, cursor: WireCursor, events: &mut Vec<AcpEvent>) {
        if !cursor.forks() {
            return;
        }
        let message = match cursor.before_message() {
            Some(id) => Some(id.to_string()),
            None if self.turn.is_some() && self.profile().cuts_prompt(&cursor.cursor_id) => {
                self.cuts.running.take()
            }
            None => None,
        };
        self.cut_here(message, Some(cursor.cursor_id), events);
    }

    /// `cut`, in the session open (or being loaded).
    fn cut_here(
        &self,
        message: Option<String>,
        cursor: Option<String>,
        events: &mut Vec<AcpEvent>,
    ) {
        let session = match &self.phase {
            Phase::Ready(session) => Some(session),
            _ => self.opts.resume.as_ref(),
        };
        if let Some(session) = session {
            self.cut(message, session.clone(), cursor, events);
        }
    }

    fn cut(
        &self,
        message: Option<String>,
        session: SessionId,
        cursor: Option<String>,
        events: &mut Vec<AcpEvent>,
    ) {
        if self.caps.session_capabilities.fork.is_some()
            && let Some(message) = message
        {
            events.push(AcpEvent::Cut {
                message,
                session,
                cursor,
            });
        }
    }
}
