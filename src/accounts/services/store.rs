//! The accounts as the app holds them (a GPUI global): the accounts file, read once at startup and saved on every
//! change, and the folder accounts live under. A file that can't be read is never written over. Must not: draw.

use crate::accounts::{AccountId, Accounts, AccountsError};
use gpui::{App, Global};
use std::path::{Path, PathBuf};

pub(crate) struct Store {
    accounts: Accounts,
    /// `~/.config/fuxx/accounts`: each account's folder is `<root>/<agent>/<id>`.
    root: PathBuf,
    /// `~/.config/fuxx/accounts.json`.
    file: PathBuf,
    /// Why the file couldn't be read: then nothing is saved over it.
    broken: Option<String>,
}

impl Global for Store {}

impl Store {
    /// The accounts kept in fuxx's config folder `config` (`~/.config/fuxx`).
    pub(crate) fn at(config: &Path) -> Self {
        let file = config.join("accounts.json");
        let (accounts, broken) = match Accounts::load(&file) {
            Ok(accounts) => (accounts, None),
            Err(e) => {
                eprintln!("fuxx: accounts: {e}; not saving over it");
                (Accounts::default(), Some(e.to_string()))
            }
        };
        Store {
            accounts,
            root: config.join("accounts"),
            file,
            broken,
        }
    }

    pub(crate) fn accounts(&self) -> &Accounts {
        &self.accounts
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Changes the accounts with `change` and saves them; refused (nothing changed) while the file can't be read.
    pub(crate) fn change<T>(
        &mut self,
        change: impl FnOnce(&mut Accounts) -> T,
    ) -> Result<T, AccountsError> {
        if let Some(reason) = &self.broken {
            return Err(AccountsError::Read {
                path: self.file.clone(),
                reason: reason.clone(),
            });
        }
        let mut next = self.accounts.clone();
        let out = change(&mut next);
        next.save(&self.file)?;
        self.accounts = next;
        Ok(out)
    }
}

/// Reads the accounts file from fuxx's config folder (`$XDG_CONFIG_HOME/fuxx` or `~/.config/fuxx`), before any tab.
pub(crate) fn init(cx: &mut App) {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let settings = crate::settings::settings_path(&home, xdg.as_deref());
    let config = settings.parent().map(Path::to_path_buf).unwrap_or_default();
    cx.set_global(Store::at(&config));
}

/// The account a tab of `agent` starts on (the one it `saved`, else the active one) and the environment that points
/// the agent there. No accounts global (a scene): System, nothing set.
pub(crate) fn tab_start(
    saved: Option<AccountId>,
    agent: &str,
    cx: &App,
) -> (AccountId, Vec<(String, String)>) {
    let Some(store) = cx.try_global::<Store>() else {
        return (saved.unwrap_or_else(AccountId::system), Vec::new());
    };
    let id = super::account_for_tab(saved, agent, &store.accounts);
    let env = super::start_env(&store.accounts, &store.root, agent, &id);
    (id, env)
}
