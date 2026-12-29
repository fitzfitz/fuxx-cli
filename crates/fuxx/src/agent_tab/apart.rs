//! A message to the agent that isn't the box's: comments on a page (Browser 1), one typed on the phone (M11bh).
//! Must not: take what waits in the box, move the view you look at, or answer an ask of the agent's.

use gpui::Context;

use super::shared::HeldTo;
use super::{AgentTab, AgentTabEvent, Attachment};

impl AgentTab {
    /// `text` with `attachments` goes to the agent as a message of yours, now or once it can. Asleep, or paused for its
    /// classic view, the same check as the box's message comes first.
    pub(crate) fn send_apart(
        &mut self,
        text: String,
        attachments: Vec<Attachment>,
        cx: &mut Context<Self>,
    ) {
        if self.provider.is_none() {
            return;
        }
        self.open(cx);
        // What you send answers any guess.
        self.suggestion = None;
        let attachments: Vec<_> = attachments
            .into_iter()
            .map(|a| self.named_here(a))
            .collect();
        if (self.paused || self.asleep()) && !self.held_for_update(cx) {
            self.queued.push((text, attachments, HeldTo::Main));
            if !self.wake_first(cx) {
                cx.emit(AgentTabEvent::ResumeAsked(None));
            }
            cx.notify();
            return;
        }
        self.apply_held(cx);
        self.idle.sent |= self.working() && !self.waiting.is_empty();
        self.go(text, attachments, HeldTo::Main, cx);
    }
}
