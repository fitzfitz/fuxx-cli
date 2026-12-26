//! How a tab starts on an account (M11aw): the one it kept (else the active one), its folder made, and whether it runs
//! on the active account (only then do its rate limits tell the agent's usage). Must not: draw.

use super::Store;
use crate::accounts::{AccountId, Accounts};
use gpui::App;

/// How a tab of an agent starts (`Store::tab_start`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TabStart {
    pub(crate) id: AccountId,
    /// What points the agent at it.
    pub(crate) env: Vec<(String, String)>,
    /// Whether the tab's account is noted with it: not while the file can't be read (it would lose the one it had).
    pub(crate) save: bool,
}

impl Store {
    /// How a tab of `agent` starts: on the account it `saved`, else the active one, with its folder made (`0700`).
    /// While the file can't be read, a saved account is kept (its folder from its id) and not saved again.
    pub(crate) fn tab_start(&self, saved: Option<AccountId>, agent: &str) -> TabStart {
        let (id, save) = match (&self.broken, saved) {
            (Some(_), saved) => (saved.unwrap_or_else(AccountId::system), false),
            (None, saved) => (super::account_for_tab(saved, agent, &self.accounts), true),
        };
        let folder = (!id.is_system())
            .then(|| Accounts::folder(&self.root, agent, &id))
            .flatten();
        let env = match folder {
            Some(_) if save && self.accounts.get(agent, &id).is_none() => Vec::new(),
            Some(_) => match super::prepare_folder(&self.root, agent, &id) {
                Ok(folder) => super::env_for(agent, &folder),
                Err(e) => {
                    eprintln!("fuxx: accounts: {e}");
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
        TabStart { id, env, save }
    }

    /// The account an agent started with `env` runs on; System when `env` names none (or one since removed).
    pub(crate) fn account_of(&self, agent: &str, env: &[(String, String)]) -> AccountId {
        let runs = |id: &AccountId| {
            super::start_env(&self.accounts, &self.root, agent, id) == env && !env.is_empty()
        };
        let mut added = self.accounts.of(agent).map(|a| &a.id);
        added
            .find(|id| runs(id))
            .cloned()
            .unwrap_or_else(AccountId::system)
    }

    /// Whether a tab started with `env` runs on `agent`'s active account (its rate limits are the usage's).
    pub(crate) fn on_active(&self, agent: &str, env: &[(String, String)]) -> bool {
        let id = self.accounts.active_for(agent);
        super::start_env(&self.accounts, &self.root, agent, &id) == env
    }
}

/// How a tab of `agent` starts (`Store::tab_start`). No accounts global (a scene): System, nothing set, nothing saved.
pub(crate) fn tab_start(saved: Option<AccountId>, agent: &str, cx: &App) -> TabStart {
    match cx.try_global::<Store>() {
        Some(store) => store.tab_start(saved, agent),
        None => TabStart {
            id: saved.unwrap_or_else(AccountId::system),
            env: Vec::new(),
            save: false,
        },
    }
}

/// Whether a tab started with `env` runs on `agent`'s active account (no accounts global, a scene: yes).
pub(crate) fn on_active(agent: &str, env: &[(String, String)], cx: &App) -> bool {
    cx.try_global::<Store>()
        .is_none_or(|store| store.on_active(agent, env))
}

/// The account an agent started with `env` runs on (no accounts global, a scene: System).
pub(crate) fn account_of(agent: &str, env: &[(String, String)], cx: &App) -> AccountId {
    cx.try_global::<Store>()
        .map_or_else(AccountId::system, |store| store.account_of(agent, env))
}
