//! ACP's drafts as fuxx shows them: a form question as today's question card (and your answer back as the form's),
//! a subagent's end as a lane's, a plan approval's plan. Pure. Owns: nothing; maps `fuxx_acp`'s draft types.

use crate::providers::{LaneEnd, PlanDraft, QAnswer, QOption, Question, plan_title};
use fuxx_acp::{FormAnswer, FormQuestion, StopReason, ToolCall, ToolKind};

/// Today's card for one form question. A title that is itself a question is the card's text; else it is the
/// header, and the form's own words (`message`, one question) or the title are the text.
pub(super) fn question(q: &FormQuestion, message: &str, only: bool) -> Question {
    let description = q.description.as_deref().filter(|d| !d.trim().is_empty());
    let (header, text) = match description {
        // Several questions: each one's words are its field's description (I4).
        Some(words) => (q.title.clone(), words.to_string()),
        None if q.title.trim_end().ends_with('?') => (String::new(), q.title.clone()),
        None if only && !message.is_empty() => (q.title.clone(), message.to_string()),
        None => (q.title.clone(), q.title.clone()),
    };
    Question {
        header,
        text,
        options: q
            .options
            .iter()
            .map(|o| QOption {
                label: o.label.clone(),
                description: o.description.clone().unwrap_or_default(),
                preview: None,
            })
            .collect(),
        multi: q.multi,
    }
}

/// Your answers (one per question, in order, by option label) as the form's.
pub(super) fn answers(questions: &[FormQuestion], answers: &[QAnswer]) -> Vec<FormAnswer> {
    questions
        .iter()
        .zip(answers)
        .map(|(q, a)| FormAnswer {
            key: q.key.clone(),
            picked: a
                .labels
                .iter()
                .filter_map(|label| {
                    q.options
                        .iter()
                        .find(|o| &o.label == label)
                        .map(|o| o.value.clone())
                })
                .collect(),
            other: a.other.clone(),
        })
        .collect()
}

/// How a lane ended, from why its subagent stopped.
pub(super) fn lane_end(stop: &StopReason) -> LaneEnd {
    match stop {
        StopReason::EndTurn => LaneEnd::Done,
        StopReason::Cancelled => LaneEnd::Stopped,
        StopReason::MaxTokens => LaneEnd::Failed("It hit its length limit".into()),
        StopReason::Refusal => LaneEnd::Failed("It declined".into()),
        StopReason::Other(reason) => LaneEnd::Failed(reason.clone()),
    }
}

/// The plan a plan approval (a `switch_mode` call) shows: its text content.
pub(super) fn plan(call: &ToolCall) -> Option<PlanDraft> {
    if call.kind != ToolKind::SwitchMode {
        return None;
    }
    let markdown = call.content.iter().find_map(|c| match c {
        fuxx_acp::ToolContent::Text(text) if !text.trim().is_empty() => Some(text.clone()),
        _ => None,
    })?;
    Some(PlanDraft {
        title: plan_title(&markdown),
        markdown,
        file: None,
    })
}
