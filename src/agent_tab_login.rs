//! An agent tab's Log in (M11aw, note 97): the error that says the agent isn't logged in gets a Log in button; the
//! Workspace runs the sign-in in a terminal tab, and once the account reads logged in the tab starts the agent again
//! and sends the message that met the error.

use gpui::Context;

use super::{AgentTab, AgentTabEvent};
use crate::agent_conversation::Item;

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
    pub(crate) fn retry_after_login(&mut self, cx: &mut Context<Self>) {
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
        if let Some(cut) = cut {
            self.conversation.keep_first(cut);
        }
        let resume = if self.run.started {
            self.conversation_id()
        } else {
            self.start.resume.clone()
        };
        self.spawn_process(resume, cx);
        if let Some((text, attachments)) = resend {
            self.say(text, attachments);
        }
        self.after_change(true, cx);
    }
}
