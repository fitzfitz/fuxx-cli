//! What scripting keeps (Arch 3d): its switch, and the window's connections and what they wait for. Must not: run a
//! request (`workspace_api` does).

use std::path::PathBuf;

use fuxx_base::config::{Entry, switch_from_entries};
use fuxx_ui::settings::Setting;
use fuxx_wire::events::WaitTable;
use gpui::Global;

use crate::api_server::Conn;
use crate::workspace_api::Deferred;

/// Whether scripts can talk to fuxx.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptingSettings {
    /// `scripting`: whether the scripting socket starts (default on).
    pub on: bool,
}

impl Global for ScriptingSettings {}

impl Setting for ScriptingSettings {
    const KEYS: &'static [&'static str] = &["scripting"];

    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (on, warnings) = switch_from_entries(entries, "scripting", true);
        (Self { on }, warnings)
    }
}

pub(crate) struct Scripting {
    /// The socket this fuxx serves; none when it isn't serving (scripting off, or another fuxx has it). Decides the
    /// shells' and agents' scripting variables.
    pub(crate) socket: Option<PathBuf>,
    /// Connections that asked for events (`events.subscribe`).
    pub(crate) subscribers: Vec<Conn>,
    /// Pending `session.wait`s.
    pub(crate) waits: WaitTable<Conn>,
    /// Whether their 200 ms check is running (only while some are pending).
    pub(crate) waits_ticking: bool,
    /// The active session as of the last `focus.changed`.
    pub(crate) focused: Option<u64>,
    /// Requests that read a screen not arrived yet from the background service.
    pub(crate) deferred: Vec<Deferred>,
    /// Whether their check is running.
    pub(crate) deferred_ticking: bool,
}

impl Scripting {
    pub(crate) fn new(socket: Option<PathBuf>) -> Self {
        Self {
            socket,
            subscribers: Vec::new(),
            waits: WaitTable::new(),
            waits_ticking: false,
            focused: None,
            deferred: Vec::new(),
            deferred_ticking: false,
        }
    }
}

#[cfg(test)]
#[path = "scripting_state_tests.rs"]
mod tests;
