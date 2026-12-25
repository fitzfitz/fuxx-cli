//! The Welcome card's rules (M11k): its rows, which one is chosen, what a pick opens and what
//! it replaces, and its words. Pure: the card (`welcome.rs`) draws and wires them.

use fuxx_ui::components::list::{self, Ends, FromNone, StepRule};
use std::path::Path;

use crate::agent_detect::Found;
use crate::restore::{Launch, SavedSession};
use fuxx_agent::presets::Preset;

pub const TITLE: &str = "Welcome to fuxx";
pub const SUBTITLE: &str = "A terminal for running AI coding agents.";
pub const HEADING_FOLDER: &str = "Pick a folder";
pub const HEADING_AGENT: &str = "Start an agent";
pub const HEADING_SHORTCUTS: &str = "Three shortcuts";
pub const CHOOSE: &str = "Choose\u{2026}";
pub const PLAIN_TERMINAL: &str = "Plain terminal";
pub const NO_PRESETS: &str = "No agent presets set.";
pub const HINT: &str = "Enter start \u{b7} \u{2191}\u{2193} choose \u{b7} Esc skip";
pub const SKIP: &str = "Skip";
pub const OPEN_TERMINAL: &str = "Open Terminal";
/// Chore 41: in the folder field, while an agent would start in the home folder.
pub const FOLDER_NUDGE: &str = "Agents work here. Choose your project folder.";
pub const COPY: &str = "Copy";
pub const COPIED: &str = "Copied";

/// Each shortcut: the action's name (its key is read from the bindings) and its line.
pub const SHORTCUTS: [(&str, &str); 3] = [
    (
        "workspace::OpenPalette",
        "Command palette \u{2014} do anything",
    ),
    ("workspace::NewWorkspace", "New workspace for another agent"),
    (
        "workspace::NextNeedingYou",
        "Go to the agent that needs you",
    ),
];

/// Why the card is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The first run, over the terminal fuxx opened by itself (its id).
    FirstRun { over: u64 },
    /// Opened from the Help menu.
    Help,
}

/// What the card starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Preset(Preset),
    Plain,
}

/// The card's rows, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Folder,
    Preset(usize),
    Plain,
}

/// Folder, one row per preset, then the plain terminal.
pub fn rows(presets: usize) -> Vec<Row> {
    let mut rows = vec![Row::Folder];
    rows.extend((0..presets).map(Row::Preset));
    rows.push(Row::Plain);
    rows
}

/// The next row down or up from `at`, round (a row not in `rows` counts as the first).
pub fn step(rows: &[Row], at: Row, down: bool) -> Row {
    let Some(first) = rows.first().copied() else {
        return at;
    };
    let Some(i) = rows.iter().position(|r| *r == at) else {
        return first;
    };
    let rule = StepRule {
        ends: Ends::Wrap,
        from_none: FromNone::First,
        selectable: None,
    };
    list::step(Some(i), rows.len(), if down { 1 } else { -1 }, &rule).map_or(first, |i| rows[i])
}

/// The row chosen at first (and while detection hasn't been overruled by a key): the first
/// preset found; else the plain terminal when every preset is missing (or there are none);
/// else the first preset.
pub fn default_row(found: &[Found]) -> Row {
    if let Some(i) = found.iter().position(|f| *f == Found::Yes) {
        Row::Preset(i)
    } else if found.iter().all(|f| *f == Found::No) {
        Row::Plain
    } else {
        Row::Preset(0)
    }
}

/// The session `choice` opens in `folder`; home is no project.
pub fn start_launch(folder: &Path, home: Option<&Path>, choice: &Choice) -> Launch {
    let project = (home != Some(folder)).then(|| folder.to_path_buf());
    let (preset, run_preset) = match choice {
        Choice::Preset(p) => (Some(p.clone()), true),
        Choice::Plain => (None, false),
    };
    Launch {
        saved: SavedSession {
            project,
            preset,
            ..SavedSession::default()
        },
        run_preset,
    }
}

/// What a pick does.
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    /// Nothing to open: the terminal already there is what was asked for.
    JustClose,
    /// Open the launch; close the terminal `close_after` once the new one exists.
    Open { close_after: Option<u64> },
}

/// A plain terminal in home on the first run is what is already open. Otherwise a pick opens
/// a new session, and on the first run replaces the first terminal if it is still alive and
/// alone (`over_alone`).
pub fn pick_effect(
    origin: Origin,
    over_alone: bool,
    choice: &Choice,
    folder_is_home: bool,
) -> Effect {
    match origin {
        Origin::FirstRun { .. } if *choice == Choice::Plain && folder_is_home => Effect::JustClose,
        Origin::FirstRun { over } if over_alone => Effect::Open {
            close_after: Some(over),
        },
        _ => Effect::Open { close_after: None },
    }
}

/// The primary button's label.
pub fn start_label(choice: &Choice) -> String {
    match choice {
        Choice::Preset(p) => format!("Start {}", p.name),
        Choice::Plain => OPEN_TERMINAL.to_string(),
    }
}

/// Whether the card nudges you to choose a project (chore 41): an agent is chosen, and the
/// folder is home.
pub fn folder_nudge(folder_is_home: bool, choice: &Choice) -> bool {
    folder_is_home && matches!(choice, Choice::Preset(_))
}

/// The command that installs preset `preset`'s program, when it wasn't found on your PATH and
/// fuxx knows one (chore 41).
pub fn install_hint(found: Found, preset: &Preset) -> Option<&'static str> {
    let program = preset.command.split_whitespace().next()?;
    (found == Found::No)
        .then(|| fuxx_agent::presets::install_command(program))
        .flatten()
}

/// The word beside a preset row, if any.
pub fn status_word(found: Found) -> Option<&'static str> {
    match found {
        Found::Checking => Some("Checking\u{2026}"),
        Found::No => Some("Not found on your PATH"),
        Found::Yes | Found::Unknown => None,
    }
}

#[cfg(test)]
#[path = "welcome_items_tests.rs"]
mod tests;
