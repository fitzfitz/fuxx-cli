//! Sign-ins under way (Task 4): each sign-in terminal fuxx opened, the account it logs in, and the agent tab that waits
//! on it (its Log in). When the terminal ends, the account's status decides whether the tab sends its message again.
//! Must not: run anything.

use crate::accounts::{AccountId, Accounts, Status};
use fuxx_workspace::model::TabId;

/// What a sign-in terminal is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Wait {
    pub(crate) agent: String,
    pub(crate) account: AccountId,
    /// The agent tab whose Log in opened it (None: the Agents page or the Welcome card).
    pub(crate) tab: Option<TabId>,
}

/// The sign-in terminals open now, by session id.
#[derive(Debug, Default)]
pub(crate) struct SignInWaits(Vec<(u64, Wait)>);

impl SignInWaits {
    /// Session `session` runs the sign-in `wait` says; a tab's newer sign-in replaces its older one (it retries once).
    pub(crate) fn opened(&mut self, session: u64, wait: Wait) {
        if wait.tab.is_some() {
            self.0.retain(|(_, w)| w.tab != wait.tab);
        }
        self.0.push((session, wait));
    }

    /// Session `session` ended: what it was for, if it was a sign-in (once).
    pub(crate) fn ended(&mut self, session: u64) -> Option<Wait> {
        let at = self.0.iter().position(|(s, _)| *s == session)?;
        Some(self.0.remove(at).1)
    }
}

/// The tab to send its message again after the sign-in `wait` ended with the account reading `status`: unless it
/// reads logged out. An agent with no status (agy) reads Unknown; its sign-in closes its terminal only when it worked.
pub(crate) fn retry_tab(wait: &Wait, status: &Status) -> Option<TabId> {
    wait.tab.filter(|_| *status != Status::LoggedOut)
}

/// Whether `agent`'s account `id` can be signed in: System, or one on the list (not one removed while a tab used it: its
/// login would be one fuxx no longer shows or removes).
pub(crate) fn can_sign_in(accounts: &Accounts, agent: &str, id: &AccountId) -> bool {
    id.is_system() || accounts.get(agent, id).is_some()
}

/// A sign-in a screen asks the Workspace for (it opens the terminal tab).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SignInAsk {
    /// A new account of `agent`, signed in the agent's way `way`.
    Add { agent: String, way: usize },
    /// Log in to `agent`'s account `account` the agent's way `way`.
    LogIn {
        agent: String,
        account: AccountId,
        way: usize,
    },
}
