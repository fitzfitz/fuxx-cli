//! Removing an account (Task 4): the agent's own logout runs in the account's folder first (so it forgets the login
//! where it keeps it, a Keychain item included), then the folder is deleted, then the account leaves the list. Deletes
//! nothing but a real folder inside the accounts folder. Must not: touch System (your own login).

use super::delete_folder;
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
    // No environment would sign out your own login: nothing to remove that way (an agent with only its own login).
    let env = super::env_for(agent, &folder);
    if env.is_empty() {
        return None;
    }
    let sign_out = fuxx_agent::providers::acp::account_ways(agent)
        .sign_out
        .map(|words| words.iter().map(|w| w.to_string()).collect());
    Some(Removal {
        agent: agent.to_string(),
        id: id.clone(),
        env,
        sign_out,
        folder,
    })
}

/// Whether the folder is deleted after the sign-out: when it worked or there was none (`signed_out` None), or when it
/// failed before for this account (you said Remove again).
pub(crate) fn delete_after(signed_out: Option<bool>, failed_before: bool) -> bool {
    signed_out != Some(false) || failed_before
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
    let failed_before = store.sign_out_failed(agent, id);
    let label = store
        .accounts()
        .get(agent, id)
        .map_or_else(String::new, |a| a.label.clone());
    let was_active = store.accounts().active_for(agent) == *id;
    cx.spawn(async move |cx| {
        let job = removal.clone();
        let done = cx
            .background_executor()
            .spawn(async move {
                let signed_out = job
                    .sign_out
                    .as_ref()
                    .map(|argv| super::run_for_why(argv, &job.env));
                if let Some(Err(why)) = &signed_out
                    && !delete_after(Some(false), failed_before)
                {
                    return Done::SignOutFailed(why.clone());
                }
                match delete_folder(&root, &job.folder) {
                    Ok(()) => Done::Removed,
                    Err(e) => Done::DeleteFailed(e.to_string()),
                }
            })
            .await;
        cx.update(|cx| {
            let (agent, id) = (&removal.agent, &removal.id);
            let store = cx.global_mut::<Store>();
            let forget = match done {
                Done::SignOutFailed(why) => {
                    store.note_sign_out_failed(agent, id);
                    store.report(format!(
                        "Couldn't sign {label} out ({why}). Its folder is kept: Remove again to delete it anyway."
                    ));
                    false
                }
                Done::DeleteFailed(why) => {
                    store.report(format!("Couldn't remove {label}: {why}"));
                    false
                }
                Done::Removed => store.change(|a| a.remove(agent, id)).is_ok() && was_active,
            };
            // System is active again: its usage, not the removed account's.
            if forget {
                crate::agent_catalog::forget_usage(agent, cx);
            }
        });
    })
    .detach();
}

/// How a Remove ended.
enum Done {
    Removed,
    /// The agent's sign-out failed (why): the folder is kept.
    SignOutFailed(String),
    DeleteFailed(String),
}
