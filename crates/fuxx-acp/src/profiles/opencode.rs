//! opencode through its own machine mode, `opencode acp` (1.19.6 recorded in M11ax Task 0, note 96). Owns: opencode's
//! program and its login hint. Its modes and models come as plain config options; it showed no extras to read (a
//! subagent is a plain `task` call with no child-session data).

use super::{AccountWays, AcpProfile, SignIn};
use std::path::Path;

pub struct Opencode;

/// The opencode profile.
pub static PROFILE: Opencode = Opencode;

impl AcpProfile for Opencode {
    fn command(&self) -> Vec<String> {
        vec![self.program().to_string(), "acp".to_string()]
    }

    fn program(&self) -> &'static str {
        "opencode"
    }

    /// opencode keeps its logins (`auth.json`) and database under its data folder, its locks under its state folder
    /// (note 97); its config stays yours.
    fn account_env(&self, folder: &Path) -> Vec<(String, String)> {
        vec![
            (
                "XDG_DATA_HOME".into(),
                folder.join("data").display().to_string(),
            ),
            (
                "XDG_STATE_HOME".into(),
                folder.join("state").display().to_string(),
            ),
        ]
    }

    /// Its data folder (`XDG_DATA_HOME`'s `opencode`, else `~/.local/share/opencode`): its database and logins.
    fn session_home(&self, env: &[(String, String)], home: &Path) -> Option<std::path::PathBuf> {
        let data = env.iter().find(|(k, _)| k == "XDG_DATA_HOME");
        Some(
            data.map_or_else(|| home.join(".local/share"), |(_, v)| v.into())
                .join("opencode"),
        )
    }

    /// Its CLI's `auth` commands (1.19.6; what `opencode acp` offers at `initialize`). Its logins are only in the
    /// folder, so deleting it logs out.
    fn account_ways(&self) -> AccountWays {
        AccountWays {
            sign_ins: &[SignIn {
                label: "Log in to a provider",
                command: &["opencode", "auth", "login"],
            }],
            status: Some(&["opencode", "auth", "list"]),
            sign_out: None,
            note: Some(
                "An added account moves opencode's data and state folders, and the commands it runs see them too.",
            ),
        }
    }

    fn login_hint(&self) -> Option<&'static str> {
        Some("opencode isn't logged in: run `opencode auth login` in a terminal")
    }
}
