//! Starting an agent on an account (Task 2): the environment that points it at the account's folder, asked of the
//! agent's own profile, and the account a tab runs on. Must not: name an agent's variables (each profile owns its).

use crate::accounts::{AccountId, Accounts};
use std::path::Path;

/// The environment that starts `agent` on the account in `folder`: its profile's (`AcpProfile::account_env`, Codex's
/// own), for its stream tabs and its Native tabs alike. Empty for an agent with only its own login.
pub(crate) fn env_for(agent: &str, folder: &Path) -> Vec<(String, String)> {
    fuxx_agent::providers::acp::account_env(agent, folder)
}

/// Whether `agent` can have accounts besides System: only one its profile can point at a folder.
pub(crate) fn can_add(agent: &str) -> bool {
    !env_for(agent, Path::new("/")).is_empty()
}

/// The environment that starts `agent` on account `id` under `root`: none for System, nor for an id not (or no longer)
/// among `accounts`.
pub(crate) fn start_env(
    accounts: &Accounts,
    root: &Path,
    agent: &str,
    id: &AccountId,
) -> Vec<(String, String)> {
    if accounts.get(agent, id).is_none() {
        return Vec::new();
    }
    Accounts::folder(root, agent, id)
        .map(|folder| env_for(agent, &folder))
        .unwrap_or_default()
}

/// The account a tab of `agent` runs on: the one it `saved` (it keeps it through a switch and a restart), else the
/// active one. A saved account since removed is System.
pub(crate) fn account_for_tab(
    saved: Option<AccountId>,
    agent: &str,
    accounts: &Accounts,
) -> AccountId {
    match saved {
        Some(id) if id.is_system() || accounts.get(agent, &id).is_some() => id,
        Some(_) => AccountId::system(),
        None => accounts.active_for(agent),
    }
}
