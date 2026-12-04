//! The accounts file, `~/.config/fuxx/accounts.json`: each added account's agent, id and label, the next id, and which
//! account is active per agent. No secrets. An account's folder is never stored: it is always `<root>/<agent>/<id>`,
//! from names checked here, so a hand-edited file can't point fuxx anywhere else. Must not: read an agent's folder.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The id of the login an agent has without fuxx (its own default folder): never stored, never removed.
const SYSTEM: &str = "system";

/// An account's id: `system`, or `a<number>` given by `Accounts::add`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct AccountId(String);

impl AccountId {
    pub(crate) fn system() -> Self {
        Self(SYSTEM.into())
    }

    /// An id as a file or a saved tab names it; `Accounts::folder` checks it before any use.
    #[cfg(test)]
    pub(crate) fn from_file(id: &str) -> Self {
        Self(id.into())
    }

    pub(crate) fn is_system(&self) -> bool {
        self.0 == SYSTEM
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// One added account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Account {
    /// The agent's name (`ProviderInfo::name`: `claude`, `codex`, …).
    pub(crate) agent: String,
    pub(crate) id: AccountId,
    /// Your name for it ("Work").
    pub(crate) label: String,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum AccountsError {
    #[error("couldn't read {path}: {reason}")]
    Read { path: PathBuf, reason: String },
    #[error("couldn't save {path}: {reason}")]
    Write { path: PathBuf, reason: String },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Accounts {
    /// The number the next added account's id gets: ids are never given twice, so a saved tab whose account was
    /// removed never starts on a newer one.
    #[serde(default)]
    next: u32,
    #[serde(default)]
    list: Vec<Account>,
    /// The active account per agent; an agent not named here uses System.
    #[serde(default)]
    active: BTreeMap<String, AccountId>,
}

impl Accounts {
    /// The file at `path`; no file is no accounts. Entries with names `folder` would refuse are dropped.
    pub(crate) fn load(path: &Path) -> Result<Self, AccountsError> {
        let read_error = |reason: String| AccountsError::Read {
            path: path.to_path_buf(),
            reason,
        };
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(read_error(e.to_string())),
        };
        let mut accounts: Self =
            serde_json::from_str(&text).map_err(|e| read_error(e.to_string()))?;
        accounts
            .list
            .retain(|a| valid_agent(&a.agent) && valid_id(&a.id));
        let list = accounts.list.clone();
        accounts.active.retain(|agent, id| {
            id.is_system() || list.iter().any(|a| &a.agent == agent && &a.id == id)
        });
        let highest = accounts.list.iter().filter_map(|a| number(&a.id)).max();
        accounts.next = accounts
            .next
            .max(highest.map_or(0, |n| n.saturating_add(1)));
        Ok(accounts)
    }

    /// Writes the file (`0600`, through a temporary file and a rename); a missing folder is made `0700`, an existing
    /// one is left as it is.
    pub(crate) fn save(&self, path: &Path) -> Result<(), AccountsError> {
        use std::io::Write;
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        let write_error = |e: std::io::Error| AccountsError::Write {
            path: path.to_path_buf(),
            reason: e.to_string(),
        };
        if let Some(parent) = path.parent().filter(|p| !p.exists()) {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(parent)
                .map_err(write_error)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| write_error(e.into()))?;
        let temporary = path.with_extension("json.tmp");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(write_error)?;
        file.write_all(text.as_bytes()).map_err(write_error)?;
        file.sync_all().map_err(write_error)?;
        std::fs::rename(&temporary, path).map_err(write_error)
    }

    /// A new account for `agent` named `label`, with an id no account ever had.
    /// (A counter at its top, only from a hand-edited file, takes the lowest number no listed account has.)
    pub(crate) fn add(&mut self, agent: &str, label: &str) -> Account {
        let taken = |n: u32| self.list.iter().any(|a| number(&a.id) == Some(n));
        let n = match self.next.checked_add(1) {
            Some(after) if !taken(self.next) => std::mem::replace(&mut self.next, after),
            _ => (0..=u32::MAX).find(|&n| !taken(n)).unwrap_or(u32::MAX),
        };
        let account = Account {
            agent: agent.into(),
            id: AccountId(format!("a{n}")),
            label: label.into(),
        };
        self.list.push(account.clone());
        account
    }

    pub(crate) fn rename(&mut self, agent: &str, id: &AccountId, label: &str) -> bool {
        match self
            .list
            .iter_mut()
            .find(|a| a.agent == agent && &a.id == id)
        {
            Some(account) => {
                account.label = label.into();
                true
            }
            None => false,
        }
    }

    /// Takes the account off the list (its folder is the caller's to delete); System becomes active if it was.
    pub(crate) fn remove(&mut self, agent: &str, id: &AccountId) -> Option<Account> {
        let at = self
            .list
            .iter()
            .position(|a| a.agent == agent && &a.id == id)?;
        if self.active.get(agent) == Some(id) {
            self.active.remove(agent);
        }
        Some(self.list.remove(at))
    }

    /// Makes `id` the account new tabs of `agent` use: System or one of its accounts.
    pub(crate) fn set_active(&mut self, agent: &str, id: &AccountId) -> bool {
        if id.is_system() {
            self.active.remove(agent);
            return true;
        }
        if self.get(agent, id).is_none() {
            return false;
        }
        self.active.insert(agent.into(), id.clone());
        true
    }

    pub(crate) fn active_for(&self, agent: &str) -> AccountId {
        self.active
            .get(agent)
            .cloned()
            .unwrap_or_else(AccountId::system)
    }

    /// `agent`'s added accounts, in the order they were added.
    pub(crate) fn of<'a>(&'a self, agent: &'a str) -> impl Iterator<Item = &'a Account> {
        self.list.iter().filter(move |a| a.agent == agent)
    }

    pub(crate) fn get(&self, agent: &str, id: &AccountId) -> Option<&Account> {
        self.list.iter().find(|a| a.agent == agent && &a.id == id)
    }

    /// The folder of account `id` of `agent` under `root` (`~/.config/fuxx/accounts`): `<root>/<agent>/<id>`. None for
    /// System, and for any name that isn't a plain lowercase word (so nothing can reach outside `root`).
    pub(crate) fn folder(root: &Path, agent: &str, id: &AccountId) -> Option<PathBuf> {
        (valid_agent(agent) && valid_id(id)).then(|| root.join(agent).join(id.as_str()))
    }
}

/// A plain lowercase word: letters, digits, `-` and `_`, at most 40.
fn word(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn valid_agent(agent: &str) -> bool {
    word(agent)
}

fn valid_id(id: &AccountId) -> bool {
    !id.is_system() && word(id.as_str())
}

/// The number in an id `add` gave (`a7` → 7).
fn number(id: &AccountId) -> Option<u32> {
    id.as_str().strip_prefix('a')?.parse().ok()
}
