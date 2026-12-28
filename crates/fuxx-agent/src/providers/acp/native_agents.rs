//! The agents fuxx runs only the Native way, with their own looks (M11ax): Codex through its app-server, opencode and
//! Gemini CLI over ACP — each with its modes, its client and how to install it (note 96). Owns: their data.

use super::provider::{AcpProvider, Client, Look, OwnUsage};
use crate::providers::Logo;
use crate::providers::{ModeChoice, ProviderInfo};
use crate::updates::{OwnUpdater, Updates};
use fuxx_acp::profiles;

/// A look of an agent fuxx runs only this way (its modes come from its provider); `logo` its mark
/// (the icons chore, 2026-12-04), none for an added agent (its letters show).
pub(super) const fn look(
    name: &'static str,
    label: &'static str,
    badge: &'static str,
    rgb: u32,
    logo: Option<Logo>,
) -> ProviderInfo {
    ProviderInfo {
        name,
        label,
        badge,
        who: ("\u{25c6}", label),
        badge_rgb: rgb,
        logo,
        interrupts: true,
        modes: &[],
        default_mode: None,
    }
}

/// Codex through its own `codex app-server`; its modes are `fuxx_codex`'s approval presets (Task 3).
static CODEX: AcpProvider = AcpProvider::new(
    Look::Own {
        info: &look("codex", "Codex", "CX", 0x2f3a46, Some(Logo::Codex)),
        classic: &["codex", "resume"],
        usage: OwnUsage::Asked,
        sessions: Some(&crate::providers::codex::SESSIONS),
    },
    Client::Codex,
    &[
        ModeChoice {
            id: "read-only",
            label: "Read only",
            about: "Ask before every command and edit",
        },
        ModeChoice {
            id: "auto",
            label: "Auto",
            about: "Edit and run commands in the workspace; ask before anything outside it",
        },
        ModeChoice {
            id: "full-access",
            label: "Full access",
            about: "Never ask; full disk and network access",
        },
        ModeChoice {
            id: "plan",
            label: "Plan",
            about: "Plan first and ask questions; change nothing",
        },
    ],
    || crate::presets::install_command("codex"),
)
.updated_by(&Updates {
    label: "Codex",
    program: fuxx_codex::PROGRAM,
    package: Some("@openai/codex"),
    own: Some(OwnUpdater {
        words: &["codex", "update"],
        takes_version: false,
    }),
    by_itself: false,
})
// It takes the limit it is given (`tool_timeout_sec`).
.waits(25)
.names_ours(crate::providers::codex::own_step)
.runs_helpers(crate::providers::codex::own_helper);

/// opencode through `opencode acp`; its modes as its `mode` option names them (Task 0).
static OPENCODE: AcpProvider = AcpProvider::new(
    Look::Own {
        info: &look("opencode", "opencode", "OC", 0x3a3a3a, Some(Logo::OpenCode)),
        classic: &["opencode", "--session"],
        usage: OwnUsage::Probe {
            probe: crate::providers::opencode::usage_probe,
            read: crate::providers::opencode::read_usage,
        },
        sessions: Some(&crate::providers::opencode::SESSIONS),
    },
    Client::Acp(&profiles::opencode::PROFILE),
    &[
        ModeChoice {
            id: "build",
            label: "Build",
            about: "Edit files and run commands",
        },
        ModeChoice {
            id: "plan",
            label: "Plan",
            about: "Plan and read only; change nothing",
        },
    ],
    || crate::presets::install_command("opencode"),
)
.models_by(crate::providers::opencode::model_key)
.updated_by(&Updates {
    label: "OpenCode",
    program: "opencode",
    package: Some("opencode-ai"),
    own: Some(OwnUpdater {
        words: &["opencode", "upgrade"],
        takes_version: true,
    }),
    // It updates itself only from its own terminal UI, never as fuxx runs it (1.19.6).
    by_itself: false,
})
// A call of over two minutes that says it still runs came back (opencode 1.19.6, 2026-12-27).
.waits(9)
.names_ours(crate::providers::opencode::own_step);

/// Gemini CLI through `gemini --acp`; its modes as Gemini names them (Task 0). Its `--resume` takes "latest" or an
/// index, not a session id: no classic view.
static GEMINI: AcpProvider = AcpProvider::new(
    Look::Own {
        info: &look("gemini", "Gemini", "GM", 0x2b4c8c, Some(Logo::Gemini)),
        classic: &[],
        usage: OwnUsage::None,
        sessions: Some(&crate::providers::gemini::SESSIONS),
    },
    Client::Acp(&profiles::gemini::PROFILE),
    &[
        ModeChoice {
            id: "default",
            label: "Default",
            about: "Ask before edits and commands",
        },
        ModeChoice {
            id: "autoEdit",
            label: "Auto edit",
            about: "Approve file edits without asking",
        },
        ModeChoice {
            id: "yolo",
            label: "YOLO",
            about: "Approve everything without asking",
        },
        ModeChoice {
            id: "plan",
            label: "Plan",
            about: "Plan first; change nothing",
        },
    ],
    || crate::presets::install_command("gemini"),
)
// Its own limit is 10 minutes (0.72).
.waits(9)
.names_ours(crate::providers::gemini::own_step);

/// The three, for finding one by its name.
pub(super) const ALL: [&AcpProvider; 3] = [&CODEX, &OPENCODE, &GEMINI];
