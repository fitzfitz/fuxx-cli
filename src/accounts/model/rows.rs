//! What the account screens show (Task 4): one row per account (System first), its status in words, the name a new
//! account gets, and Remove's question. Must not: draw, or change the accounts.

use crate::accounts::{AccountId, Accounts, How, Shown, Status};
use crate::agent_detect::Found;

/// The row of your own login, as a terminal has it.
pub(crate) const SYSTEM: &str = "System";

/// One account as the Agents page and the usage popover list it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AccountRow {
    pub(crate) id: AccountId,
    pub(crate) label: String,
    /// Its status in words (`status_words`).
    pub(crate) status: String,
    /// New tabs of the agent start on it.
    pub(crate) active: bool,
    /// Read as logged out: the row offers Log in.
    pub(crate) logged_out: bool,
}

/// `agent`'s accounts, System first, each with its status as `shown` gives it.
pub(crate) fn rows(
    accounts: &Accounts,
    agent: &str,
    shown: impl Fn(&AccountId) -> Shown,
) -> Vec<AccountRow> {
    let active = accounts.active_for(agent);
    std::iter::once((AccountId::system(), SYSTEM.to_string()))
        .chain(accounts.of(agent).map(|a| (a.id.clone(), a.label.clone())))
        .map(|(id, label)| {
            let status = shown(&id);
            AccountRow {
                active: id == active,
                logged_out: status == Shown::Known(Status::LoggedOut),
                status: status_words(agent, &status),
                id,
                label,
            }
        })
        .collect()
}

/// `shown` in a row's words: `Logged in as you@example.com · subscription`, `Not logged in`, …
pub(crate) fn status_words(agent: &str, shown: &Shown) -> String {
    let (who, how) = match shown {
        Shown::NotChecked | Shown::Checking => return "Checking\u{2026}".into(),
        Shown::Known(Status::LoggedOut) => return "Not logged in".into(),
        Shown::Known(Status::Unknown) => return "Status not known".into(),
        Shown::Known(Status::LoggedIn { who, how }) => (who, how),
    };
    let how = match how {
        How::Subscription => Some("subscription"),
        How::Console => Some("Console (API billing)"),
        How::ApiKey => Some(crate::accounts::status::api_key_words(agent)),
        How::Other => None,
    };
    let lead = match who {
        Some(who) => format!("Logged in as {who}"),
        None => "Logged in".into(),
    };
    match how {
        Some(how) => format!("{lead} \u{b7} {how}"),
        None => lead,
    }
}

/// The name a new account of `agent` gets (System is the first): `Account 2`, `Account 3`, … — one not taken.
pub(crate) fn next_label(accounts: &Accounts, agent: &str) -> String {
    (2..)
        .map(|n| format!("Account {n}"))
        .find(|label| !accounts.of(agent).any(|a| a.label == *label))
        .unwrap_or_default()
}

/// Remove's question: the account it asks about, until you answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RemoveAsk(Option<(String, AccountId)>);

impl RemoveAsk {
    /// Ask about `agent`'s account `id` (in place of any other question).
    pub(crate) fn ask(&mut self, agent: &str, id: &AccountId) {
        self.0 = Some((agent.to_string(), id.clone()));
    }

    pub(crate) fn is_asking(&self, agent: &str, id: &AccountId) -> bool {
        self.0.as_ref().is_some_and(|(a, i)| a == agent && i == id)
    }

    /// Yes to the question about `agent`'s account `id`: true (and the question is gone) only if it was asked.
    pub(crate) fn confirm(&mut self, agent: &str, id: &AccountId) -> bool {
        let asked = self.is_asking(agent, id);
        if asked {
            self.0 = None;
        }
        asked
    }

    pub(crate) fn cancel(&mut self) {
        self.0 = None;
    }
}

/// The Welcome card's button beside an agent that isn't logged in, and beside one that is.
pub(crate) const LOG_IN: &str = "Log in";
pub(crate) const ACCOUNTS: &str = "Accounts\u{2026}";

/// What a Welcome preset row says about its agent's login.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Login {
    Nothing,
    /// "Not logged in", with Log in.
    NotLoggedIn,
    /// "Logged in as …" (its words), with Accounts….
    LoggedIn(String),
}

/// The login line of an agent `found` on the PATH whose active account reads `shown` (None: no agent fuxx can log
/// in).
pub(crate) fn login_line(found: Found, shown: Option<&Shown>) -> Login {
    match (found, shown) {
        (Found::Yes, Some(Shown::Known(Status::LoggedOut))) => Login::NotLoggedIn,
        (Found::Yes, Some(Shown::Known(Status::LoggedIn { who, .. }))) => Login::LoggedIn(
            who.as_ref()
                .map_or_else(|| "Logged in".into(), |w| format!("Logged in as {w}")),
        ),
        _ => Login::Nothing,
    }
}
