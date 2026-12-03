//! Antigravity over ACP, through its own `agy acp` (1.5.20 recorded in Task 0). Owns: agy's ACP specifics.

use super::AcpProfile;

pub struct Agy;

/// The agy profile.
pub static PROFILE: Agy = Agy;

impl AcpProfile for Agy {
    fn command(&self) -> Vec<String> {
        vec![self.program().to_string(), "acp".to_string()]
    }

    fn program(&self) -> &'static str {
        "agy"
    }
}
