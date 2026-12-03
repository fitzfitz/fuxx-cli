//! The ACP twins of fuxx's two agents: each the stream provider's look (name, label, badge, logo) with its ACP
//! modes, its `fuxx_acp` profile and how to install its ACP program. Owns: the agent-specific data of this folder.

use super::provider::AcpProvider;
use crate::providers::{ModeChoice, Provider, agy, claude};
use fuxx_acp::profiles;

/// Claude Code through `claude-agent-acp`; its modes as the adapter names them (Task 0).
static CLAUDE: AcpProvider = AcpProvider::new(
    &claude::CLAUDE,
    &profiles::claude::PROFILE,
    &[
        ModeChoice {
            id: "default",
            label: "Manual",
            about: "Always ask before making changes",
        },
        ModeChoice {
            id: "acceptEdits",
            label: "Accept edits",
            about: "Automatically accept all file edits",
        },
        ModeChoice {
            id: "plan",
            label: "Plan",
            about: "Create a plan before making changes",
        },
        ModeChoice {
            id: "auto",
            label: "Auto",
            about: "Claude handles permission decisions",
        },
        ModeChoice {
            id: "bypassPermissions",
            label: "Bypass permissions",
            about: "Accepts all permissions",
        },
    ],
    || Some("npm install -g @agentclientprotocol/claude-agent-acp"),
);

/// Antigravity through `agy acp`; its modes as agy names them (Task 0).
static AGY: AcpProvider = AcpProvider::new(
    &agy::AGY,
    &profiles::agy::PROFILE,
    &[
        ModeChoice {
            id: "default",
            label: "Default",
            about: "Ask before edits and commands, per your permission settings",
        },
        ModeChoice {
            id: "accept-edits",
            label: "Accept edits",
            about: "Approve file edits in the workspace without asking",
        },
        ModeChoice {
            id: "auto",
            label: "Auto",
            about: "Approve edits and safe commands; ask before irreversible actions",
        },
        ModeChoice {
            id: "plan",
            label: "Plan",
            about: "Plan carefully before executing a task",
        },
    ],
    || crate::presets::install_command("agy"),
);

/// The ACP twin of agent `agent` (its stream provider's name), if fuxx has one.
pub(crate) fn by_name(agent: &str) -> Option<&'static dyn Provider> {
    [&CLAUDE, &AGY]
        .into_iter()
        .find(|p| p.agent() == agent)
        .map(|p| p as &'static dyn Provider)
}

/// The agents fuxx can run over ACP, by name.
pub(crate) fn names() -> Vec<&'static str> {
    [&CLAUDE, &AGY].into_iter().map(|p| p.agent()).collect()
}
