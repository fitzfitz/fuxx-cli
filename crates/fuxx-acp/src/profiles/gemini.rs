//! Gemini CLI through its own machine mode, `gemini --acp` (0.72.0 recorded in M11ax Task 0, note 96; older builds
//! named the flag `--experimental-acp`). Owns: Gemini's program and its login hint.

use super::{AccountWays, AcpProfile, BackgroundShell, SignIn, SubagentCall};
use crate::event::ToolCall;
use std::path::Path;

pub struct Gemini;

/// The Gemini profile.
pub static PROFILE: Gemini = Gemini;

impl AcpProfile for Gemini {
    /// `Command moved to background (PID: N). …` (0.72.0): its log is `tmp/background-processes/background-N.log`
    /// under its `.gemini` folder; it says nothing when it ends (fuxx watches the process).
    fn background_shell(&self, _call: &ToolCall, output: &str) -> Option<BackgroundShell> {
        let rest = output.split("moved to background (PID: ").nth(1)?;
        let pid: u32 = rest.split(')').next()?.trim().parse().ok()?;
        let log = format!("tmp/background-processes/background-{pid}.log");
        Some(BackgroundShell {
            pid,
            log: Some(log.into()),
        })
    }

    /// A delegation: a call titled `Delegating to agent '<name>'` (0.72.0, M11bj Task 1), with no input.
    fn subagent_call(&self, call: &ToolCall) -> Option<SubagentCall> {
        let name = call
            .title
            .strip_prefix("Delegating to agent '")?
            .strip_suffix('\'')?;
        Some(SubagentCall {
            title: name.to_string(),
            task: None,
        })
    }

    fn command(&self) -> Vec<String> {
        vec![self.program().to_string(), "--acp".to_string()]
    }

    fn program(&self) -> &'static str {
        "gemini"
    }

    /// Gemini keeps a Google login in `<folder>/.gemini/oauth_creds.json`; file storage keeps a typed API key there
    /// too, not in the one Keychain item every folder shares (note 97). Never `GEMINI_FORCE_ENCRYPTED_FILE_STORAGE`:
    /// it moves Google logins into that shared item.
    fn account_env(&self, folder: &Path) -> Vec<(String, String)> {
        vec![
            ("GEMINI_CLI_HOME".into(), folder.display().to_string()),
            ("GEMINI_FORCE_FILE_STORAGE".into(), "true".into()),
        ]
    }

    /// Its `.gemini` folder: under `GEMINI_CLI_HOME` (an account's folder), else under your home.
    fn session_home(&self, env: &[(String, String)], home: &Path) -> Option<std::path::PathBuf> {
        let base = env.iter().find(|(k, _)| k == "GEMINI_CLI_HOME");
        Some(
            base.map_or_else(|| home.to_path_buf(), |(_, v)| v.into())
                .join(".gemini"),
        )
    }

    /// Gemini signs in from its own screen (no terminal login over ACP, no status command: fuxx reads its files).
    fn account_ways(&self) -> AccountWays {
        AccountWays {
            sign_ins: &[SignIn {
                label: "Sign in (then type /quit)",
                command: &["gemini"],
            }],
            status: None,
            sign_out: None,
            note: Some(
                "An added account starts empty: your settings and MCP servers stay with your own login.",
            ),
        }
    }

    fn login_hint(&self) -> Option<&'static str> {
        Some("Gemini isn't logged in: run `gemini` in a terminal and sign in")
    }
}
