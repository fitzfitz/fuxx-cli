//! A branch (a Rewind's or a Fork's) from its start until its agent says it is open: the next start makes it again while it
//! isn't, and when it can't open, a rewind goes back and a fork says why, with what was sent back in the box. Must not:
//! let such a tab go on with a new conversation, or with the whole old one, under a cut chat.

use super::*;

impl AgentTab {
    /// This run's branch (a Rewind's or a Fork's) while its agent hasn't said it is open.
    pub(in crate::agent_tab) fn unopened_branch(&self) -> Option<Branch> {
        self.run.branch.clone().filter(|_| !self.run.started)
    }

    /// The branch the next start makes: the one asked for, else the last run's if that ended (or was replaced) before it
    /// opened. Without it the agent would go on with the whole old conversation, or with none, under a cut chat.
    pub(in crate::agent_tab) fn branch_due(&mut self) -> Option<Branch> {
        let unopened = self.unopened_branch();
        self.rw.branch_next.take().or(unopened)
    }

    /// The next start makes no branch.
    pub(in crate::agent_tab) fn forget_branch(&mut self) {
        self.rw.branch_next = None;
        self.run.branch = None;
    }

    /// The branch a rewind started ended before the agent said it started (`why`): the old
    /// conversation back (never a fresh one), and what was sent to the branch back in the box.
    /// False when this run was no rewind's.
    pub(in crate::agent_tab) fn rewind_failed(
        &mut self,
        why: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.unopened_branch().is_none() {
            return false;
        }
        let Some(undo) = self.rw.undo.take() else {
            return false;
        };
        let sends = std::mem::take(&mut self.run.sends);
        self.go_back_to(undo, cx);
        let why = format!("Couldn't rewind: {why}");
        self.conversation.apply(Event::Notice(why.clone()));
        // What waited was for the branch too.
        self.drop_calls(Ending::Failed(why), cx);
        self.unqueue(cx);
        self.sends_back(sends, cx);
        true
    }

    /// What was sent to a branch that never started, back in the box, before what it holds.
    fn sends_back(&mut self, sends: Vec<(String, Vec<Attachment>)>, cx: &mut Context<Self>) {
        if sends.is_empty() {
            return;
        }
        let typed = self.composer.read(cx).text().to_string();
        let held = std::mem::take(&mut self.attachments);
        let texts: Vec<&str> = (sends.iter().map(|(t, _)| t.as_str()))
            .chain((!typed.trim().is_empty()).then_some(typed.as_str()))
            .collect();
        let text = texts.join("\n\n");
        let attachments = sends.into_iter().flat_map(|(_, a)| a).collect();
        self.put_back(text, attachments, cx);
        self.attachments.extend(held);
    }

    /// The agent can't make the branch this run was started for (`why`; its process still runs). A rewind's: the old
    /// conversation back. A fork's: the tab says why, and your next send tries the same branch again: a new
    /// conversation would know nothing of the chat it shows.
    pub(in crate::agent_tab) fn branch_refused(&mut self, why: &str, cx: &mut Context<Self>) {
        self.catalog_unanswered(cx);
        self.end_process();
        if self.rewind_failed(why, cx) {
            return;
        }
        self.exited = true;
        let sends = std::mem::take(&mut self.run.sends);
        if !sends.is_empty() {
            self.conversation.keep_first(self.run.first_item);
        }
        let why = format!("Couldn't fork: {why}");
        self.conversation.failed_to_start(&why);
        self.failed(why, cx);
        self.sends_back(sends, cx);
    }
}
