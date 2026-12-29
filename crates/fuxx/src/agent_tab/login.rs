//! An agent tab's Log in (M11aw, note 97): the error that says the agent isn't logged in gets a Log in button; the
//! Workspace runs the sign-in in a terminal tab, and once the account reads logged in the tab starts the agent again
//! and sends the message that met the error.

use gpui::Context;

use super::shared::HeldTo;
use super::{AgentTab, AgentTabEvent};
use fuxx_agent::agent_conversation::Item;

impl AgentTab {
    /// Whether error row `error` says the tab's agent isn't logged in: the row shows Log in.
    pub(crate) fn login_needed(&self, error: &str) -> bool {
        self.provider
            .is_some_and(|p| crate::accounts::needs_login(p.info().name, error))
    }

    /// The error row's Log in: the Workspace opens the sign-in (the first login the agent offered, else its own).
    pub(crate) fn log_in(&mut self, cx: &mut Context<Self>) {
        cx.emit(AgentTabEvent::LogIn(self.login_methods.clone()));
    }

    /// The sign-in worked: the agent starts again (on the same conversation once one began) and the message that met
    /// the login error is sent again; its rows and the error go. With no message (the session failed as it opened),
    /// only the error rows at the end go.
    /// Nothing happens unless the tab still waits on its login (its last message met the error, nothing since).
    pub(crate) fn retry_after_login(&mut self, cx: &mut Context<Self>) {
        if !awaits_login(self.conversation.items(), |e| self.login_needed(e)) {
            return;
        }
        // Asleep (M11ba): the same check as a message first.
        if self.wake_first(cx) {
            self.idle.login = true;
            return;
        }
        self.start_after_login(cx);
    }

    /// `retry_after_login` once the agent may start; false when the tab doesn't wait on its login any more.
    pub(super) fn start_after_login(&mut self, cx: &mut Context<Self>) -> bool {
        if !awaits_login(self.conversation.items(), |e| self.login_needed(e)) {
            return false;
        }
        let resend = self.run.sends.pop();
        let items = self.conversation.items();
        let cut = match resend {
            Some(_) => items
                .iter()
                .rposition(|i| matches!(i, Item::You { .. }))
                .filter(|&ix| ix >= self.run.first_item),
            None => Some(
                items
                    .iter()
                    .rposition(|i| !matches!(i, Item::Error(_)))
                    .map_or(0, |ix| ix + 1),
            ),
        };
        if let Some(mut cut) = cut {
            // The same error, said as the session failed to open: the message had waited for that.
            let needs = |i: &Item| matches!(i, Item::Error(e) if self.login_needed(e));
            while cut > self.run.first_item && needs(&items[cut - 1]) {
                cut -= 1;
            }
            self.conversation.keep_first(cut);
        }
        let resume = if self.run.started {
            self.conversation_id()
        } else {
            self.start.resume.clone()
        };
        self.spawn_process(resume, cx);
        if let Some((text, attachments)) = resend {
            match self.chat_due() {
                true => (self.queued).insert(0, (text, attachments, HeldTo::Main)),
                false => self.say(text, attachments),
            }
        }
        self.after_change(true, cx);
        true
    }
}

/// Whether `items` end waiting on a login: since your last message (or from the start), an error `needs` says is the
/// agent not being logged in.
fn awaits_login(items: &[Item], needs: impl Fn(&str) -> bool) -> bool {
    items
        .iter()
        .rev()
        .take_while(|i| !matches!(i, Item::You { .. }))
        .any(|i| matches!(i, Item::Error(e) if needs(e)))
}

#[cfg(test)]
#[path = "login_tests.rs"]
mod tests;
