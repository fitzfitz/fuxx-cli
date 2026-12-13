//! Status probes (Task 3): an account's login status, from the agent's own status command run with the account's
//! environment, or from its files (Gemini has no command). Blocking: the caller runs it off the UI thread. Must not:
//! read an agent's secrets (only the files and words that say whether it is logged in).

use crate::accounts::{Status, status};
use std::path::Path;

/// Runs a command (program first) with an environment; its output (stdout, and stderr where the command joins it), or
/// None when it couldn't run or took too long.
pub(crate) type Run<'a> = dyn Fn(&[String], &[(String, String)]) -> Option<String> + 'a;

/// The login status of `agent`'s account in `folder` (None: its own login, under your `home`).
pub(crate) fn read_status(agent: &str, folder: Option<&Path>, home: &Path, run: &Run) -> Status {
    if agent == "gemini" {
        return gemini_files(&folder.unwrap_or(home).join(".gemini"));
    }
    let Some(command) = fuxx_agent::providers::acp::account_ways(agent).status else {
        return Status::Unknown; // agy, an added agent: it can't say
    };
    let argv: Vec<String> = command.iter().map(|w| w.to_string()).collect();
    let env = folder.map(|f| super::env_for(agent, f)).unwrap_or_default();
    match run(&argv, &env) {
        Some(output) => status::parse(agent, &output),
        None => Status::Unknown,
    }
}

/// Gemini's status from its folder: its settings, whether its Google login file is there, its account's email.
fn gemini_files(dir: &Path) -> Status {
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
    status::gemini(
        read("settings.json").as_deref(),
        dir.join("oauth_creds.json").is_file(),
        read("google_accounts.json").as_deref(),
    )
}

/// How long a status command may take before its row says Unknown.
const DEADLINE: std::time::Duration = std::time::Duration::from_secs(10);

/// The real `Run`: the command in your home folder with the login `PATH` (as a tab's agent gets it), killed past
/// `DEADLINE`. Blocks: background only.
pub(crate) fn run_command(argv: &[String], env: &[(String, String)]) -> Option<String> {
    run_for_why(argv, env).ok()
}

/// `run_command`, with why it failed.
pub(crate) fn run_for_why(argv: &[String], env: &[(String, String)]) -> Result<String, String> {
    let probe = fuxx_agent::providers::Probe {
        argv: argv.to_vec(),
        stdin: Vec::new(),
        until: None,
        env: env.to_vec(),
    };
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    let path = crate::agent_catalog::login_path();
    crate::agent_catalog::run_probe(&probe, &home, path.as_deref(), DEADLINE)
}
