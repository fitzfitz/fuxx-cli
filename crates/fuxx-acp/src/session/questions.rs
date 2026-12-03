//! The agent's questions (`elicitation/create` forms): shown as a question, answered with your picks and words,
//! skipped, or cancelled when you stop the turn; a form fuxx can't draw is declined at once and said, so the agent
//! never waits. Owns: the open questions. Must not: answer for you.

use super::client::AcpClient;
use crate::event::{AcpEvent, FormAnswer, Output, QuestionAsk};
use crate::ids::RpcId;
use crate::wire::drafts::{self, ElicitationCreate};
use crate::wire::rpc::Outgoing;
use crate::wire::types;
use serde_json::Value;

/// The notice when a question can't be shown.
const CANT_SHOW: &str = "The agent asked something fuxx can't show";

impl AcpClient {
    pub(super) fn on_elicitation(&mut self, id: RpcId, params: Value, o: &mut Output) {
        let form = types::read::<ElicitationCreate>(params).ok();
        let Some((form, questions)) = form.and_then(|f| f.questions().map(|q| (f, q))) else {
            o.lines.push(Outgoing::respond(&id, drafts::decline()));
            return o.events.push(AcpEvent::Notice(CANT_SHOW.into()));
        };
        self.questions.insert(id.clone(), questions.clone());
        o.events.push(AcpEvent::Question(QuestionAsk {
            ask: id,
            call: form.call(),
            message: form.message,
            questions,
        }));
    }

    pub(super) fn answer_question(&mut self, ask: &RpcId, answers: &[FormAnswer], o: &mut Output) {
        if let Some(questions) = self.questions.remove(ask) {
            o.lines
                .push(Outgoing::respond(ask, drafts::accept(&questions, answers)));
        }
    }

    pub(super) fn skip_question(&mut self, ask: &RpcId, o: &mut Output) {
        if self.questions.remove(ask).is_some() {
            o.lines.push(Outgoing::respond(ask, drafts::decline()));
        }
    }

    /// Every question still open is withdrawn (the turn is being stopped).
    pub(super) fn cancel_questions(&mut self, o: &mut Output) {
        for (ask, _) in self.questions.drain() {
            o.lines.push(Outgoing::respond(&ask, drafts::cancel()));
        }
    }
}
