//! An asleep or paused agent tab goes on (R13, M11ba): what the Workspace's check answers, and what goes once it says yes. Must
//! not: start the agent while anything else holds its conversation.

use super::*;

impl AgentTab {
    /// The conversation to go on with when its agent starts again, saved with the tab: never one with nothing said in
    /// it. The agent keeps none (Claude), so all a resume could say is that it couldn't.
    pub(super) fn resumable(&self) -> Option<String> {
        idle::resume_on_start(
            self.spoken(),
            self.conversation_id(),
            self.start.resume.clone(),
        )
    }

    /// A message from the paused tab (`ResumeAsked`), now that the Workspace knows whether
    /// another process holds the conversation (`holder`, from a fresh `ps`; `terminal`: the
    /// classic view's name, while it is open). Sent (the process started again with
    /// `--resume`, the box cleared unless you edited it during the check), or a notice saying
    /// why not with `text` left in the box: never a second writer of one conversation, nor a
    /// start without an answer.
    pub fn resume_after_classic(
        &mut self,
        text: Option<String>,
        holder: Holder,
        terminal: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        use crate::workspace_agent::{AfterClassic, after_classic, held_notice};
        let sent = text.clone().unwrap_or_default();
        let again = self.take_again();
        let after_update = std::mem::take(&mut self.update_hold.checking);
        self.checked();
        match after_classic(self.paused || self.asleep(), holder != Holder::Free) {
            AfterClassic::Warn => {
                self.idle.login = false;
                let notice = held_notice(self.label(), &holder, terminal.as_deref());
                // A call that woke it can't go either: its caller hears why.
                self.drop_calls(
                    match (&holder, &terminal) {
                        (Holder::Held, Some(_)) => Ending::InClassic,
                        _ => Ending::Failed(notice.clone()),
                    },
                    cx,
                );
                self.conversation.apply(Event::Notice(notice));
                // Something else holds the conversation: what waited for an update isn't sent later behind your back.
                if after_update {
                    self.unqueue(cx);
                }
                self.after_change(true, cx);
                return;
            }
            AfterClassic::Respawn
                if std::mem::take(&mut self.idle.login) && self.start_after_login(cx) =>
            {
                self.flush_queued()
            }
            AfterClassic::Respawn => {
                self.paused = false;
                let resume = self.resumable();
                self.spawn_process(resume, cx);
                self.flush_queued();
                match text {
                    Some(text) => self.send(text, cx),
                    None => self.after_change(true, cx),
                }
            }
            AfterClassic::Send => {
                if let Some(text) = text {
                    self.send(text, cx);
                }
            }
        }
        // What was typed while the check ran stays (Enter pressed again: it goes).
        self.after_wake(&sent, again, cx);
    }
}
