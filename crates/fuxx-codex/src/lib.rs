//! fuxx-codex — fuxx's client for Codex's `codex app-server` (M11ax).
//!
//! A GPUI-free, sans-IO state machine, the twin of `fuxx_acp::AcpClient` behind the same `fuxx_acp::AgentClient`
//! trait: Codex's stdout lines go in, your actions go in; the same `fuxx_acp` events and the lines to write to Codex's
//! stdin come out. The app owns the process and every other I/O. This file is the crate's only public door.
//! Must not: spawn processes, touch the disk, or know GPUI.

mod delete;
mod list_models;
mod menus;
mod one_shot;
mod rpc;
mod session;

pub use delete::{delete_thread_lines, delete_thread_reply};
pub use list_models::{list_models_lines, list_models_reply};
pub use session::{CodexClient, LOGIN_HINT};

/// The program, as looked up on `PATH`.
pub const PROGRAM: &str = "codex";

/// The environment that points Codex at an account's `folder` (fuxx's accounts, note 97): its `auth.json` and config
/// live there.
pub fn account_env(folder: &std::path::Path) -> Vec<(String, String)> {
    vec![("CODEX_HOME".into(), folder.display().to_string())]
}

/// Codex's folder for a session started with `env`: `CODEX_HOME` (an account's folder), else `~/.codex` under `home`.
pub fn session_home(env: &[(String, String)], home: &std::path::Path) -> std::path::PathBuf {
    env.iter()
        .find(|(k, _)| k == "CODEX_HOME")
        .map_or_else(|| home.join(".codex"), |(_, v)| v.into())
}

/// Codex's own login commands (0.174.0). Its status is words on stderr, so it runs through `sh` with stderr joined to
/// stdout (note 97).
pub const ACCOUNT_WAYS: fuxx_acp::AccountWays = fuxx_acp::AccountWays {
    sign_ins: &[
        fuxx_acp::SignIn {
            label: "ChatGPT",
            command: &["codex", "login"],
        },
        fuxx_acp::SignIn {
            label: "API key (paste it, then press Ctrl-D)",
            command: &["codex", "login", "--with-api-key"],
        },
    ],
    status: Some(&["sh", "-c", "exec codex login status 2>&1"]),
    sign_out: Some(&["codex", "logout"]),
    note: Some(
        "An added account starts empty: your config.toml and MCP servers stay with your own login.",
    ),
};

/// The command line that starts Codex's app-server, program first.
pub fn command() -> Vec<String> {
    vec![PROGRAM.to_string(), "app-server".to_string()]
}
