//! Idle agent tabs (M11ba): a finished tab does nothing and sends nothing. A model, effort or
//! mode picked outside a turn is held (`Step::Held`) until your next message, which applies
//! every held change and then goes.

use super::*;

/// At a turn's end, with `waiting` changes held and `queued` messages typed meanwhile: what
/// runs, in order — the held changes first ("apply"), then the messages ("flush"). With nothing
/// typed, the changes stay held for your next message.
pub(crate) fn send_order(waiting: usize, queued: usize) -> Vec<&'static str> {
    match (waiting, queued) {
        (_, 0) => Vec::new(),
        (0, _) => vec!["flush"],
        _ => vec!["apply", "flush"],
    }
}

impl AgentTab {
    /// Your message is going: every held change is carried out first, by today's steps (live
    /// where the agent takes it, else a restart on the same conversation, which then holds the
    /// message until the agent is back).
    pub(crate) fn apply_held(&mut self, cx: &mut Context<Self>) {
        if self.waiting.is_empty() {
            return;
        }
        let changes = std::mem::take(&mut self.waiting);
        self.apply_changes(changes, true, cx);
    }
}

#[cfg(test)]
#[path = "agent_idle_tests.rs"]
mod tests;
