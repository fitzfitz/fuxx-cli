//! opencode through its own machine mode, `opencode acp` (1.19.6 recorded in M11ax Task 0, note 96). Owns: opencode's
//! program and its login hint. Its modes and models come as plain config options; it showed no extras to read (a
//! subagent is a plain `task` call with no child-session data).

use super::AcpProfile;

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

    fn login_hint(&self) -> Option<&'static str> {
        Some("opencode isn't logged in: run `opencode auth login` in a terminal")
    }
}
