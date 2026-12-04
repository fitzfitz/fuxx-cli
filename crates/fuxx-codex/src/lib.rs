//! fuxx-codex — fuxx's client for Codex's `codex app-server` (M11ax).
//!
//! A GPUI-free, sans-IO state machine, the twin of `fuxx_acp::AcpClient` behind the same `fuxx_acp::AgentClient`
//! trait: Codex's stdout lines go in, your actions go in; the same `fuxx_acp` events and the lines to write to Codex's
//! stdin come out. The app owns the process and every other I/O. This file is the crate's only public door.
//! Must not: spawn processes, touch the disk, or know GPUI.

mod menus;
mod rpc;
mod session;

pub use session::{CodexClient, LOGIN_HINT};

/// The program, as looked up on `PATH`.
pub const PROGRAM: &str = "codex";

/// The environment that points Codex at an account's `folder` (fuxx's accounts, note 97): its `auth.json` and config
/// live there.
pub fn account_env(folder: &std::path::Path) -> Vec<(String, String)> {
    vec![("CODEX_HOME".into(), folder.display().to_string())]
}

/// The command line that starts Codex's app-server, program first.
pub fn command() -> Vec<String> {
    vec![PROGRAM.to_string(), "app-server".to_string()]
}
