//! The agents fuxx runs this way: the twins of Claude and agy (each the stream provider's look with its modes, its
//! `fuxx_acp` profile and how to install its program), then those it runs only this way (`native_agents`, `added`).
//! Owns: the twins, and finding an agent by its name.

use super::provider::{AcpProvider, Client, Look};
use super::{added, native_agents};
use crate::providers::{Branching, ModeChoice, Provider, agy, claude};
use crate::updates::{OwnUpdater, Updates};
use fuxx_acp::profiles;

/// Claude Code through `claude-agent-acp`; its modes as the adapter names them (Task 0).
static CLAUDE: AcpProvider = AcpProvider::new(
    Look::Twin(&claude::CLAUDE),
    Client::Acp(&profiles::claude::PROFILE),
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
)
.updated_by(&Updates {
    label: "Claude (Native)",
    program: "claude-agent-acp",
    package: Some("@agentclientprotocol/claude-agent-acp"),
    own: None,
    by_itself: false,
})
// As the stream twin: a silent call has 30 minutes.
.waits(25)
// Its adapter can't undo files for a client (0.120.1).
.branches(Branching {
    rewind: true,
    fork: true,
    files: false,
})
.names_ours(claude::own_step);

/// Antigravity through `agy acp`; its modes as agy names them (Task 0).
static AGY: AcpProvider = AcpProvider::new(
    Look::Twin(&agy::AGY),
    Client::Acp(&profiles::agy::PROFILE),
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
)
.updated_by(&Updates {
    label: "agy",
    program: "agy",
    package: None,
    own: Some(OwnUpdater {
        words: &["agy", "update"],
        takes_version: false,
    }),
    // Its log shows it updating itself in the background (2026-12-26).
    by_itself: true,
})
// A call of over two minutes came back (agy 1.6.4, 2026-12-27); its limit isn't documented.
.waits(9)
.names_ours(agy::own_step)
// Its Auto still asks before a server's tool that isn't marked read-only (1.6.7, 2027-01-01).
.allows_ours_in("auto");

/// The ACP provider of agent `agent` (its name, as a preset names it), if fuxx has one.
fn find(agent: &str) -> Option<&'static AcpProvider> {
    [&CLAUDE, &AGY]
        .into_iter()
        .chain(native_agents::ALL)
        .find(|p| p.agent() == agent)
        .or_else(|| added::find(agent))
}

/// The ACP provider of agent `agent`, if fuxx has one.
pub(crate) fn by_name(agent: &str) -> Option<&'static dyn Provider> {
    find(agent).map(|p| p as &'static dyn Provider)
}

/// The environment that starts `agent` on an account's `folder` (M11aw): what its profile says — the same for its
/// stream twin, which keeps its login in the same place. Empty: the agent has only its own login.
pub fn account_env(agent: &str, folder: &std::path::Path) -> Vec<(String, String)> {
    find(agent)
        .map(|p| p.client().account_env(folder))
        .unwrap_or_default()
}

/// `agent`'s own commands to log in, read its status and log out (M11aw); none known for an agent fuxx doesn't know.
pub fn account_ways(agent: &str) -> fuxx_acp::AccountWays {
    find(agent).map_or(fuxx_acp::AccountWays::NONE, |p| p.client().account_ways())
}

/// The words `agent`'s session fails with when it isn't logged in (M11aw: its tab shows Log in on them).
pub fn login_hint(agent: &str) -> Option<&'static str> {
    find(agent).and_then(|p| p.client().login_hint())
}

/// The agents that can have accounts (M11aw), as their presets name them, with their names on screen: the built-in
/// ones (an added agent keeps its own login).
pub fn account_agents() -> Vec<(&'static str, &'static str)> {
    [&CLAUDE, &AGY]
        .into_iter()
        .chain(native_agents::ALL)
        .map(|p| (p.agent(), p.info().label))
        .collect()
}

/// The agents fuxx can update (M11bk), as Settings lists them, each with its Native provider.
pub fn updatable() -> Vec<(&'static str, &'static dyn Provider)> {
    [&CLAUDE]
        .into_iter()
        .chain(native_agents::ALL)
        .chain([&AGY])
        .filter(|p| p.updates().is_some())
        .map(|p| (p.agent(), p as &'static dyn Provider))
        .collect()
}

/// Whether `agent` has a CLI of its own to run in a terminal instead (Codex, opencode, Gemini: an added agent's
/// command is a server, not a CLI).
pub fn runs_in_terminal(agent: &str) -> bool {
    native_only(agent) && added::find(agent).is_none()
}

/// Whether fuxx runs `agent` only this way (Codex, opencode, Gemini, an added agent): its tabs are Native whatever
/// the toggle says.
pub(crate) fn native_only(agent: &str) -> bool {
    find(agent).is_some_and(AcpProvider::native_only)
}
