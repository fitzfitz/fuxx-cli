//! Answering an agent's questions in words (agy takes your answers as an ordinary message): the
//! message, and an option's label without its "(Recommended)" mark. The question card (`agent_ask`)
//! shows the same labels.

use super::{QAnswer, Question};

/// `label` without its "(Recommended)" mark, when it has one: Claude's " (Recommended)" after
/// it, or agy's "(Recommended) " before it.
pub fn recommended(label: &str) -> Option<&str> {
    label
        .strip_suffix("(Recommended)")
        .map(str::trim_end)
        .or_else(|| label.strip_prefix("(Recommended)").map(str::trim_start))
        .filter(|l| !l.is_empty())
}

/// Your answers as the message an agent that `questions_by_message` gets (agy, 2026-11-24;
/// the line it took in the recording): "My answers to your questions:" and a line per answered
/// question, "- ⟨its words⟩ → ⟨the labels, your own words⟩", the Recommended mark left out. An
/// unanswered question is left out; none answered: None (nothing to send).
pub fn answer_message(questions: &[Question], answers: &[QAnswer]) -> Option<String> {
    let lines: Vec<String> = questions
        .iter()
        .zip(answers)
        .filter(|(_, a)| !a.is_empty())
        .map(|(q, a)| {
            let mut parts: Vec<&str> = a.labels.iter().map(|l| shown_label(l)).collect();
            if let Some(o) = a.other.as_deref().map(str::trim).filter(|o| !o.is_empty()) {
                parts.push(o);
            }
            format!("- {} \u{2192} {}", q.text.trim(), parts.join(", "))
        })
        .collect();
    (!lines.is_empty()).then(|| format!("My answers to your questions:\n{}", lines.join("\n")))
}

/// An option's label as the card shows it: without " (Recommended)" (a tag says it instead).
pub fn shown_label(label: &str) -> &str {
    recommended(label).unwrap_or(label)
}
