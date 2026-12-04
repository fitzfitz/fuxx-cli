//! Gemini CLI through its own machine mode, `gemini --acp` (0.72.0 recorded in M11ax Task 0, note 96; older builds
//! named the flag `--experimental-acp`). Owns: Gemini's program and its login hint.

use super::AcpProfile;

pub struct Gemini;

/// The Gemini profile.
pub static PROFILE: Gemini = Gemini;

impl AcpProfile for Gemini {
    fn command(&self) -> Vec<String> {
        vec![self.program().to_string(), "--acp".to_string()]
    }

    fn program(&self) -> &'static str {
        "gemini"
    }

    fn login_hint(&self) -> Option<&'static str> {
        Some("Gemini isn't logged in: run `gemini` in a terminal and sign in")
    }
}
