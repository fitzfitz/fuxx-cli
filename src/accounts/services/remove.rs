//! Removing an account (Task 4): the agent's own logout runs in the account's folder first (so it forgets the login
//! where it keeps it, a Keychain item included), then the folder is deleted, then the account leaves the list. Deletes
//! nothing but a real folder inside the accounts folder. Must not: touch System (your own login).

use crate::accounts::{AccountId, Accounts, Store};
use gpui::App;
use std::path::{Path, PathBuf};

/// What removing one account does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Removal {
    pub(crate) agent: String,
    pub(crate) id: AccountId,
    pub(crate) folder: PathBuf,
    /// The agent's own logout (program first), when it has one.
    pub(crate) sign_out: Option<Vec<String>>,
    /// The environment that points it at the folder.
    pub(crate) env: Vec<(String, String)>,
}

/// How `agent`'s account `id` under `root` is removed; None for System or an id not among `accounts`.
pub(crate) fn plan_removal(
    accounts: &Accounts,
    root: &Path,
    agent: &str,
    id: &AccountId,
) -> Option<Removal> {
    accounts.get(agent, id)?;
    let folder = Accounts::folder(root, agent, id)?;
    let sign_out = crate::providers::acp::account_ways(agent)
        .sign_out
        .map(|words| words.iter().map(|w| w.to_string()).collect());
    Some(Removal {
        agent: agent.to_string(),
        id: id.clone(),
        env: super::env_for(agent, &folder),
        sign_out,
        folder,
    })
}

/// Deletes `folder` and all in it: only a real folder (never a link) strictly inside `root`, with no `..` on the way.
/// One that isn't there is already gone.
pub(crate) fn delete_folder(root: &Path, folder: &Path) -> std::io::Result<()> {
    use std::path::Component;
    let refuse = |why: &str| {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("not deleting {}: {why}", folder.display()),
        ))
    };
    let inside = folder
        .strip_prefix(root)
        .ok()
        .filter(|rest| rest.components().count() > 0)
        .is_some_and(|rest| rest.components().all(|c| matches!(c, Component::Normal(_))));
    if !inside {
        return refuse("not inside the accounts folder");
    }
    match std::fs::symlink_metadata(folder) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(meta) if !meta.file_type().is_dir() => refuse("not a folder"),
        Ok(_) => std::fs::remove_dir_all(folder),
    }
}

/// Removes `agent`'s account `id` (after you said yes): its logout and the delete run off the UI thread, then it
/// leaves the list (System is active again if it was). A failed delete keeps it listed, so you can try again.
pub(crate) fn remove(agent: &str, id: &AccountId, cx: &mut App) {
    let Some(store) = cx.try_global::<Store>() else {
        return;
    };
    let Some(removal) = plan_removal(store.accounts(), store.root(), agent, id) else {
        return;
    };
    let root = store.root().to_path_buf();
    cx.spawn(async move |cx| {
        let job = removal.clone();
        let deleted = cx
            .background_executor()
            .spawn(async move {
                if let Some(argv) = &job.sign_out {
                    super::run_command(argv, &job.env);
                }
                delete_folder(&root, &job.folder)
            })
            .await;
        if let Err(e) = deleted {
            eprintln!("fuxx: accounts: {e}");
            return;
        }
        cx.update_global::<Store, _>(|store, _| {
            if let Err(e) = store.change(|a| a.remove(&removal.agent, &removal.id)) {
                eprintln!("fuxx: accounts: {e}");
            }
        });
    })
    .detach();
}
