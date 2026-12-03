//! A question the agent asks through a form (ACP's `elicitation/create`), and your answer. Owns: `QuestionAsk`,
//! `FormQuestion`, `FormOption`, `FormAnswer`. Must not: parse JSON or answer (the session does).

use crate::ids::{RpcId, ToolCallId};

/// The agent asks; `ask` names the request to answer, `call` the tool call that asks (if it says).
#[derive(Clone, Debug, PartialEq)]
pub struct QuestionAsk {
    pub ask: RpcId,
    pub call: Option<ToolCallId>,
    /// The form's own words.
    pub message: String,
    pub questions: Vec<FormQuestion>,
}

/// One question of the form: pick from `options` (several when `multi`), and/or type your own words when it has an
/// `other_key` (a question with no options is words only).
#[derive(Clone, Debug, PartialEq)]
pub struct FormQuestion {
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    pub options: Vec<FormOption>,
    pub multi: bool,
    pub other_key: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FormOption {
    /// What is sent back.
    pub value: String,
    /// What is shown.
    pub label: String,
    pub description: Option<String>,
}

/// Your answer to question `key`: the options' values you picked, and your own words.
#[derive(Clone, Debug, PartialEq)]
pub struct FormAnswer {
    pub key: String,
    pub picked: Vec<String>,
    pub other: Option<String>,
}
