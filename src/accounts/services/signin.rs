//! Signing in (Task 3): each agent's own sign-in, typed into a fuxx terminal tab with the environment that points the
//! agent at the account's folder; the tab closes itself when the sign-in succeeds (a failure stays on screen). Must
//! not: see what you type (the agent's own screen asks for it).

use crate::accounts::{AccountId, Accounts};
use std::path::{Path, PathBuf};

/// `agent`'s own ways to log in (its profile's), the usual one first; none for an agent fuxx doesn't know.
pub(crate) fn sign_ins(agent: &str) -> &'static [fuxx_acp::SignIn] {
    crate::providers::acp::account_ways(agent).sign_ins
}

/// The shell line that runs `command` (program first) for `agent`, pointed at the account in `folder` (None: its own
/// login), then closes the shell when it succeeds. Every word is quoted.
pub(crate) fn sign_in_line(
    agent: &str,
    command: &[impl AsRef<str>],
    folder: Option<&Path>,
) -> String {
    let env = folder.map(|f| super::env_for(agent, f)).unwrap_or_default();
    let quote = crate::auto_open::sh_quote;
    let words: Vec<String> = env
        .iter()
        .map(|(k, v)| format!("{k}={}", quote(v)))
        .chain(command.iter().map(|w| quote(w.as_ref())))
        .collect();
    format!("{} && exit", words.join(" "))
}

/// Makes account `id`'s folder under `root` (both `0700`) for its sign-in, and gives its path. Refused for System and
/// for any name that would leave `root`.
pub(crate) fn prepare_folder(root: &Path, agent: &str, id: &AccountId) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let folder = Accounts::folder(root, agent, id).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("no folder for account {}", id.as_str()),
        )
    })?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)?;
    // The root is fuxx's own: private even if something made it before.
    std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700))?;
    Ok(folder)
}
