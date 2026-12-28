//! Session restore: the `session-restore` setting and the saved-sessions file format.
//! Pure and GPUI-free, so the rules are unit-tested; reading and writing the file is the caller's.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use fuxx_agent::presets::Preset;
use fuxx_base::config::Entry;
use fuxx_term::ssh_target::SshTarget;
use fuxx_ui::theme::tab_color::TabColor;
use fuxx_workspace::model::split_tree::Node;
use fuxx_workspace::model::{Model, SavedPane, SavedWorkspace};

/// How much of the last run comes back at startup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RestoreMode {
    Off,
    Layout,
    #[default]
    Agents,
}

impl RestoreMode {
    /// In Preferences' order.
    pub const ALL: [RestoreMode; 3] = [Self::Off, Self::Layout, Self::Agents];

    /// As Preferences shows it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Layout => "Layout",
            Self::Agents => "Layout + agents",
        }
    }

    /// `off` / `layout` / `agents`, trimmed, any case.
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "off" => Some(Self::Off),
            "layout" => Some(Self::Layout),
            "agents" => Some(Self::Agents),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Layout => "layout",
            Self::Agents => "agents",
        }
    }

    /// The last valid `session-restore` entry wins; an empty value resets to the default. Returns
    /// the mode and a warning per invalid value (the previous value stays).
    pub fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let mut mode = Self::default();
        let mut warnings = Vec::new();
        for entry in entries.iter().filter(|e| e.key == "session-restore") {
            if entry.value.is_empty() {
                mode = Self::default();
            } else if let Some(parsed) = Self::parse(&entry.value) {
                mode = parsed;
            } else {
                warnings.push(format!(
                    "session-restore \"{}\": expected agents, layout or off",
                    entry.value
                ));
            }
        }
        (mode, warnings)
    }
}

/// The file format version written: 2 holds workspaces (M11b). Version 1 files (sessions and
/// their split layouts) still load; any other version is ignored.
pub const VERSION: u32 = fuxx_workspace::model::SAVED_VERSION;

/// One session as saved: enough to reopen it.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct SavedSession {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub project: Option<PathBuf>,
    #[serde(default)]
    pub preset: Option<Preset>,
    /// The background service's id for it (persistence on), so a reopen finds it running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daemon_id: Option<u64>,
    /// An SSH session's host and tmux choice (M10b); a restore connects again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh: Option<SshTarget>,
    /// The colour given it from its row's menu (M11); a name not known here reads as none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "fuxx_ui::theme::tab_color::lenient"
    )]
    pub color: Option<TabColor>,
    /// The folder it was last in (M11u): a reopen starts there, if it still exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<PathBuf>,
    /// The agent that ran in it when saved, by its preset's name (M11u: typed at the prompt,
    /// not started from a preset); "agents" restore starts it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

/// Everything saved about the workspace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedState {
    pub version: u32,
    #[serde(default)]
    pub active: Option<usize>,
    #[serde(default)]
    pub collapsed: Vec<PathBuf>,
    /// The SSH hosts whose groups are closed (M10b).
    #[serde(default)]
    pub collapsed_hosts: Vec<String>,
    #[serde(default)]
    pub sessions: Vec<SavedSession>,
    /// Version 1: one split layout per session (leaves are session indices); empty means all
    /// single panes. Version 2 keeps `workspaces` instead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layouts: Vec<Node<usize>>,
    /// Version 2 (M11b): the sidebar's workspaces, their panes and tabs (a terminal tab names its
    /// session by its index in `sessions`).
    #[serde(default)]
    pub workspaces: Vec<SavedWorkspace>,
    /// The focused workspace, by its index in `workspaces`.
    #[serde(default)]
    pub active_workspace: Option<usize>,
    /// The background service the sessions' `daemon_id`s belong to (its random instance id):
    /// ids from another one mean nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daemon_instance: Option<u64>,
    /// The sidebar's width as you left it (M11); none: the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidebar_width: Option<f32>,
    /// The sidebar was hidden (⌘\).
    #[serde(default)]
    pub sidebar_hidden: bool,
    /// The first-run hint card was closed, for good.
    #[serde(default)]
    pub hint_dismissed: bool,
    /// A browser window was opened with `browser-keep-data` on, so the saved (on-disk) browser
    /// data may hold something; cleared once it has been deleted.
    #[serde(default)]
    pub browser_data_kept: bool,
    /// The right sidebar was closed (M11g); a file from before it: closed.
    #[serde(default = "closed")]
    pub right_sidebar_hidden: bool,
    /// The right sidebar's width as you left it; none: the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_sidebar_width: Option<f32>,
    /// The right sidebar's panel as you left it (M11h): `files`, `changes`, `activity` or
    /// `agents`; missing or unknown: Files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_sidebar_panel: Option<String>,
    /// The Agents panel's Project / All choice (chore 2026-12-19): `project` or `all`; missing
    /// or unknown: Project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_sidebar_agents_scope: Option<String>,
    /// The Changes panel's GRAPH share of its room (chore 2026-11-20); none: 1/3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_fraction: Option<f32>,
    /// The Welcome card has been shown (M11k); a file from before it: welcomed.
    #[serde(default = "already_welcomed")]
    pub welcomed: bool,
    /// The agent box's Recent folders (M11ak), newest first; a file from before it: none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_folders: Vec<PathBuf>,
    /// The Worktrees panel's folded sections (M11bm), the project last folded first; only projects with something folded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worktree_folds: Vec<SavedFold>,
}

/// Which of the Worktrees panel's sections are folded for one project.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SavedFold {
    /// Its main folder.
    pub project: PathBuf,
    /// In use.
    #[serde(default)]
    pub used: bool,
    /// Not in use.
    #[serde(default)]
    pub unused: bool,
}

/// The right sidebar's state in a file without it: closed.
fn closed() -> bool {
    true
}

impl Default for SavedState {
    /// An empty workspace in this file version.
    fn default() -> Self {
        Self {
            version: VERSION,
            active: None,
            collapsed: Vec::new(),
            collapsed_hosts: Vec::new(),
            sessions: Vec::new(),
            layouts: Vec::new(),
            workspaces: Vec::new(),
            active_workspace: None,
            daemon_instance: None,
            sidebar_width: None,
            sidebar_hidden: false,
            hint_dismissed: false,
            browser_data_kept: false,
            right_sidebar_hidden: true,
            right_sidebar_width: None,
            right_sidebar_panel: None,
            right_sidebar_agents_scope: None,
            graph_fraction: None,
            welcomed: false,
            recent_folders: Vec::new(),
            worktree_folds: Vec::new(),
        }
    }
}

/// `welcomed` in a file without it: an existing user has no first run.
fn already_welcomed() -> bool {
    true
}

/// Whether the Welcome card is due: no readable record, or one that says it was never shown.
pub fn welcome_due(saved: Option<&SavedState>) -> bool {
    saved.is_none_or(|s| !s.welcomed)
}

/// Whether the file has anything to put back: a session, or a workspace (one of pages only
/// comes back with no terminal, M11b).
pub fn has_anything(state: &SavedState) -> bool {
    !state.sessions.is_empty() || !state.workspaces.is_empty()
}

/// Whether a restore shows anything: a terminal came back (`terminals_back`), or `model` (built
/// from the file) holds a workspace, as one of pages does with no terminal. When it doesn't, one
/// plain session opens instead.
pub fn shows_anything(model: &Model, terminals_back: bool) -> bool {
    terminals_back || !model.workspaces().is_empty()
}

/// Pretty JSON with a trailing newline.
pub fn encode(state: &SavedState) -> String {
    let mut text = serde_json::to_string_pretty(state).unwrap_or_default();
    text.push('\n');
    text
}

/// `None` for bad JSON or a version this fuxx doesn't read (1 and 2 it does).
pub fn decode(text: &str) -> Option<SavedState> {
    serde_json::from_str::<SavedState>(text)
        .ok()
        .filter(|s| (1..=VERSION).contains(&s.version))
        .filter(|s| s.workspaces.iter().all(|w| tabs_read(&w.layout)))
}

/// Every tab under `node` reads as its kind (Arch 3b): a kind this build doesn't know, or a known one whose fields
/// don't read, makes the whole file read as absent, as when the saved form was a closed enum.
fn tabs_read(node: &Node<SavedPane>) -> bool {
    match node {
        Node::Leaf(pane) => pane
            .tabs
            .iter()
            .all(|t| crate::workspace_tabs::kinds().reads(&t.kind, &t.data)),
        Node::Split { first, second, .. } => tabs_read(first) && tabs_read(second),
    }
}

/// The sessions file: the released app's, or a test build's own (debug: `cargo run`), so a
/// test build never overwrites the real one (2026-11-11).
pub fn state_path(home: &Path) -> PathBuf {
    state_path_for(home, cfg!(debug_assertions))
}

/// The sessions file for a test build (`dev`) or the released app.
pub fn state_path_for(home: &Path, dev: bool) -> PathBuf {
    let name = if dev {
        "sessions-dev.json"
    } else {
        "sessions.json"
    };
    home.join("Library/Application Support/fuxx").join(name)
}

/// A session to open: the saved description and whether to run its preset command.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Launch {
    pub saved: SavedSession,
    pub run_preset: bool,
}

/// What to open at startup: nothing, every session as a plain shell, or every session with its
/// agent started again. A session's preset is looked up by name in `presets` (today's settings),
/// so an edited preset runs its new command and a removed one leaves a plain shell.
pub fn launches(state: &SavedState, mode: RestoreMode, presets: &[Preset]) -> Vec<Launch> {
    state
        .sessions
        .iter()
        .filter_map(|s| launch(s, mode, presets))
        .collect()
}

/// One saved session's `launches` entry (`None` when the mode is off).
pub fn launch(saved: &SavedSession, mode: RestoreMode, presets: &[Preset]) -> Option<Launch> {
    if mode == RestoreMode::Off {
        return None;
    }
    // Its preset, else the agent that ran in it (M11u), looked up in today's presets.
    let preset = saved
        .preset
        .as_ref()
        .map(|p| p.name.as_str())
        .or(saved.agent.as_deref())
        .and_then(|name| presets.iter().find(|today| today.name == name))
        .cloned();
    Some(Launch {
        run_preset: mode == RestoreMode::Agents && preset.is_some(),
        saved: SavedSession {
            preset,
            ..saved.clone()
        },
    })
}

#[cfg(test)]
#[path = "restore_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "golden_sessions_tests.rs"]
mod golden_sessions_tests;
