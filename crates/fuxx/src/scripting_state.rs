//! What scripting keeps (Arch 3d): its switch, and the window's connections and what they wait for. Must not: run a
//! request (`workspace_api` does).

use std::path::{Path, PathBuf};

use fuxx_base::config::{Entry, switch_from_entries};
use fuxx_ui::settings::Setting;
use fuxx_wire::events::WaitTable;
use fuxx_wire::scripting::{ApiError, BROWSER_METHODS, Request, TAB_METHODS, of_a_tab};
use gpui::Global;

use crate::api_server::Conn;
use crate::workspace_api::Deferred;

/// Whether scripts can talk to fuxx.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptingSettings {
    /// `scripting`: whether the socket answers scripts (default on).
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
    /// The socket this fuxx serves; none when it isn't serving (another fuxx has it).
    socket: Option<PathBuf>,
    /// Whether scripts may use it. Off, it serves only the agent tabs' own tools (M11bf).
    on: bool,
    /// Connections that asked for events (`events.subscribe`).
    subscribers: Vec<Conn>,
    /// Pending `session.wait`s.
    waits: WaitTable<Conn>,
    /// Whether their 200 ms check is running (only while some are pending).
    waits_ticking: bool,
    /// The active session as of the last `focus.changed`.
    focused: Option<u64>,
    /// Requests that read a screen not arrived yet from the background service.
    deferred: Vec<Deferred>,
    /// Whether their check is running.
    deferred_ticking: bool,
}

impl Scripting {
    pub(crate) fn new(socket: Option<PathBuf>, on: bool) -> Self {
        Self {
            socket,
            on,
            subscribers: Vec::new(),
            waits: WaitTable::new(),
            waits_ticking: false,
            focused: None,
            deferred: Vec::new(),
            deferred_ticking: false,
        }
    }

    /// The socket scripts may use: decides the shells' and agents' scripting variables.
    pub(crate) fn socket(&self) -> Option<&Path> {
        self.tab_socket().filter(|_| self.on)
    }

    /// The socket the agent tabs' own tools use, whatever `scripting` says.
    pub(crate) fn tab_socket(&self) -> Option<&Path> {
        self.socket.as_deref()
    }

    /// Why `request` isn't answered: scripting is off, and it isn't an agent tab's tool (whose secret is looked at when it
    /// is answered).
    pub(crate) fn refuses(&self, request: &Request) -> Option<ApiError> {
        let own = TAB_METHODS.contains(&request.method.as_str())
            || BROWSER_METHODS.contains(&request.method.as_str()) && of_a_tab(request);
        (!self.on && !own)
            .then(|| ApiError::refused("scripting is off (scripting = off in the settings)"))
    }

    pub(crate) fn subscribers(&self) -> &[Conn] {
        &self.subscribers
    }

    pub(crate) fn subscribe(&mut self, conn: Conn) {
        self.subscribers.retain(|c| !c.peer_gone());
        self.subscribers.push(conn);
    }

    /// One event line to every subscriber; those that are gone or can't take it are dropped.
    pub(crate) fn send(&mut self, line: &str) {
        self.subscribers
            .retain(|c| !c.peer_gone() && c.send_line(line));
    }

    pub(crate) fn waits(&mut self) -> &mut WaitTable<Conn> {
        &mut self.waits
    }

    /// True: their check starts now (some are pending, and it wasn't running).
    pub(crate) fn start_waits_check(&mut self) -> bool {
        !self.waits_ticking && self.waits_check_goes_on()
    }

    /// Whether it runs again; if not, it has stopped.
    pub(crate) fn waits_check_goes_on(&mut self) -> bool {
        self.waits_ticking = !self.waits.is_empty();
        self.waits_ticking
    }

    /// Whether `focused` is another session than the last told.
    pub(crate) fn focus_moved(&mut self, focused: Option<u64>) -> bool {
        std::mem::replace(&mut self.focused, focused) != focused
    }

    /// `request` waits for its screen.
    pub(crate) fn defer(&mut self, request: Deferred) {
        self.deferred.push(request);
    }

    pub(crate) fn take_deferred(&mut self) -> Vec<Deferred> {
        std::mem::take(&mut self.deferred)
    }

    /// True: their check starts now (some wait, and it wasn't running).
    pub(crate) fn start_deferred_check(&mut self) -> bool {
        !self.deferred_ticking && self.deferred_check_goes_on()
    }

    /// Whether it runs again; if not, it has stopped.
    pub(crate) fn deferred_check_goes_on(&mut self) -> bool {
        self.deferred_ticking = !self.deferred.is_empty();
        self.deferred_ticking
    }
}

#[cfg(test)]
#[path = "scripting_state_tests.rs"]
mod tests;
