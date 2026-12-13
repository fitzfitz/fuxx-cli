//! Signing in (Task 3): each agent's own sign-in, typed into a fuxx terminal tab with the environment that points the
//! agent at the account's folder; the tab closes itself when the sign-in succeeds (a failure stays on screen). Must
//! not: see what you type (the agent's own screen asks for it).

use crate::accounts::{AccountId, Accounts};
use std::path::{Path, PathBuf};

/// `agent`'s own ways to log in (its profile's), the usual one first; none for an agent fuxx doesn't know.
pub(crate) fn sign_ins(agent: &str) -> &'static [fuxx_acp::SignIn] {
    fuxx_agent::providers::acp::account_ways(agent).sign_ins
}

/// What an added account of `agent` doesn't share with your own login (its profile's words), for the Agents page.
pub(crate) fn account_note(agent: &str) -> Option<&'static str> {
    fuxx_agent::providers::acp::account_ways(agent).note
}

/// The shell line that runs `command` (program first) for `agent`, pointed at the account in `folder` (None: its own
/// login), then closes the shell when it succeeds. Every word is quoted.
pub(crate) fn sign_in_line(
    agent: &str,
    command: &[impl AsRef<str>],
    folder: Option<&Path>,
) -> String {
    let env = folder.map(|f| super::env_for(agent, f)).unwrap_or_default();
    let words: Vec<String> = command
        .iter()
        .map(|w| crate::auto_open::sh_quote(w.as_ref()))
        .collect();
    format!("{} && exit", with_env(&env, &words.join(" ")))
}

/// Shell line `command` run with `env` (an account's: each value quoted) in front of it; none: `command` as it is.
pub(crate) fn with_env(env: &[(String, String)], command: &str) -> String {
    env.iter()
        .map(|(k, v)| format!("{k}={} ", crate::auto_open::sh_quote(v)))
        .chain(std::iter::once(command.to_string()))
        .collect()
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
    // The root, the agent's folder and the account's are fuxx's own: private even if something made them before.
    for at in [root, root.join(agent).as_path(), folder.as_path()] {
        std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(folder)
}

/// The terminal session that runs `command` for `agent` (pointed at `folder`'s account; None: its own login) in your
/// `home` folder, under the name `Log in: <title>`. Its name is no preset's: a restore opens a plain shell there.
pub(crate) fn sign_in_launch(
    agent: &str,
    command: &[impl AsRef<str>],
    folder: Option<&Path>,
    title: &str,
    home: &Path,
) -> crate::restore::Launch {
    let preset = fuxx_agent::presets::Preset {
        name: format!("Log in: {title}"),
        command: sign_in_line(agent, command, folder),
    };
    crate::restore::Launch {
        saved: crate::restore::SavedSession {
            preset: Some(preset),
            cwd: Some(home.to_path_buf()),
            ..Default::default()
        },
        run_preset: true,
    }
}

/// Whether `error` (an agent tab's error row) says `agent` isn't logged in: its own login words (M11av) are in it.
pub(crate) fn needs_login(agent: &str, error: &str) -> bool {
    fuxx_agent::providers::acp::login_hint(agent).is_some_and(|hint| error.contains(hint))
}

/// What a tab's Log in runs for `agent`: the first login the agent `offered` (ACP terminal auth, its own words), else
/// its own usual sign-in; None when fuxx knows neither.
pub(crate) fn login_command(agent: &str, offered: &[Vec<String>]) -> Option<Vec<String>> {
    offered.first().cloned().or_else(|| {
        sign_ins(agent)
            .first()
            .map(|way| way.command.iter().map(|w| w.to_string()).collect())
    })
}

/// The agent that can have accounts whose program `command` (a preset's) runs, by its first word.
pub(crate) fn agent_of_command(command: &str) -> Option<&'static str> {
    let program = command.split_whitespace().next()?;
    fuxx_agent::providers::acp::account_agents()
        .into_iter()
        .map(|(agent, _)| agent)
        .find(|agent| *agent == program)
}
