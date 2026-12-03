//! Claude Code over ACP, through the `claude-agent-acp` adapter (npm `@agentclientprotocol/claude-agent-acp`,
//! 0.114.0 recorded in Task 0). Owns: Claude's ACP specifics.

use super::AcpProfile;

pub struct Claude;

/// The Claude profile.
pub static PROFILE: Claude = Claude;

impl AcpProfile for Claude {
    fn command(&self) -> Vec<String> {
        vec![self.program().to_string()]
    }

    fn program(&self) -> &'static str {
        "claude-agent-acp"
    }
}
