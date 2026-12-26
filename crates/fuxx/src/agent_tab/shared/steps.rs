//! The pure decisions behind the tab's shared commands (M11ay and its chore): what a pick does, how `/new` and
//! `/compact` go, where a held line goes, which `@` picks become file references. Owns: no tab state.

use crate::shared_commands::{CompactRoute, Shared};
use fuxx_agent::providers::{Action, Event, Fresh};
use std::path::{Path, PathBuf};

/// The command a pick names: fuxx's own, or the agent's (as it is written in the box: `command_text`).
pub(crate) enum Picked {
    Shared(crate::shared_commands::Shared),
    Agent(String),
}

impl Picked {
    pub(crate) fn typed(&self) -> String {
        match self {
            Picked::Shared(which) => format!("/{}", which.name()),
            Picked::Agent(typed) => typed.clone(),
        }
    }
}

/// What a pick from the `/` list does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PickStep {
    /// fuxx's own command, run now (it is all the box holds).
    RunShared(Shared),
    /// The agent's own (a skill named like a shared command, `/plan`): sent now, since the line would run fuxx's.
    SendToAgent,
    /// Its text goes in the box.
    Insert,
}

/// What picking `picked` does, `alone` in the box or not, with the shared commands `offered`.
pub(crate) fn pick_step(picked: &Picked, alone: bool, offered: &[Shared]) -> PickStep {
    match picked {
        Picked::Shared(which) if alone => PickStep::RunShared(*which),
        Picked::Agent(typed) if alone && crate::shared_commands::bare(typed, offered).is_some() => {
            PickStep::SendToAgent
        }
        _ => PickStep::Insert,
    }
}

pub(crate) use crate::shared_commands::command_text;

/// The `@`-picked files (as inserted, and their path) still in `text` whose file is there: sent as file references.
pub(crate) fn file_refs(text: &str, picked: &[(String, PathBuf)]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for (typed, path) in picked {
        if mentioned(text, typed) && path.is_file() && !out.contains(path) {
            out.push(path.clone());
        }
    }
    out
}

/// Where a held line goes when the tab's queue flushes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum HeldTo {
    /// A message to the main agent.
    Main,
    /// Another tab's call (M11bf): a message to the main agent that never goes back into the box.
    Call,
    /// A message for a subagent (the lanes chore).
    Lane(super::super::lanes_view::Target),
    /// A command fuxx runs itself, held behind what waits (`/new`, `/clear`, `/compact`); its line reads `/name`.
    Shared(Shared),
}

impl HeldTo {
    /// The subagent a held message is for.
    pub(crate) fn lane(self) -> Option<super::super::lanes_view::Target> {
        match self {
            HeldTo::Lane(target) => Some(target),
            _ => None,
        }
    }
}

/// The agent's own request a held command stands for (`request`'s); a message stands for none.
pub(crate) fn held_request(to: &HeldTo, fresh: Fresh, compacts: bool) -> Option<Action> {
    match to {
        HeldTo::Shared(Shared::New | Shared::Clear) if fresh == Fresh::InPlace => {
            Some(Action::NewConversation)
        }
        HeldTo::Shared(Shared::Compact) if compacts => Some(Action::Compact),
        _ => None,
    }
}

/// Whether `typed` stands in `text` as a whole path: not inside a longer one (`crates/x/src/main.rs`,
/// `src/main.rs.bak`); closing punctuation after it is fine.
fn mentioned(text: &str, typed: &str) -> bool {
    let path_char = |c: char| c.is_alphanumeric() || "/._-~".contains(c);
    text.match_indices(typed).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after =
            text[at + typed.len()..].trim_start_matches(|c: char| ".,;:!?)]}\"'`".contains(c));
        before.is_none_or(|c| !path_char(c)) && after.chars().next().is_none_or(|c| !path_char(c))
    })
}

/// Whether `event` ends a wait for a fresh session: it is there (`Cleared`), or the agent says it can't (a failure).
pub(crate) fn ends_fresh_wait(event: &Event) -> bool {
    matches!(event, Event::Cleared | Event::TurnDone { ok: false, .. })
}

/// A fresh conversation under way (`/new`, `/clear`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FreshWait {
    None,
    /// The agent restarts for it once the turn (or the boot) ends.
    Turn,
    /// A fresh session was asked of the running agent; it says `Event::Cleared` when it is there.
    Session,
}

/// What the tab knows when `/new` comes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FreshState {
    pub(crate) paused: bool,
    pub(crate) booting: bool,
    pub(crate) ending: bool,
    pub(crate) restart_waits: bool,
    /// Messages wait in the tab already.
    pub(crate) queued: bool,
    pub(crate) has_process: bool,
    pub(crate) working: bool,
}

/// How `/new` goes now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FreshStep {
    /// In the tab's queue, behind what waits there; sent as the agent's request when the queue goes.
    Hold,
    /// The agent's own request, at once (the agent holds it behind its running turn).
    Request,
    /// A restart without resume once the turn (or boot) ends.
    WaitTurn,
    RestartNow,
    /// The classic view has the conversation: the tab starts a new one beside it.
    BesideClassic,
}

/// How `/compact` goes now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CompactStep {
    /// The agent's own request.
    Request,
    /// `/compact` as a message (a paused tab asks for the conversation back first, as for any message).
    Text,
    /// The classic view has the conversation: a notice says so.
    InClassic,
}

/// How `/compact` goes by `route`, the tab `paused` or not.
pub(crate) fn compact_step(route: Option<CompactRoute>, paused: bool) -> Option<CompactStep> {
    Some(match route? {
        CompactRoute::Action if paused => CompactStep::InClassic,
        CompactRoute::Action => CompactStep::Request,
        CompactRoute::Text => CompactStep::Text,
    })
}

/// What a paused tab's `/compact` says.
pub(crate) const COMPACT_IN_CLASSIC: &str = "This conversation is open in the classic view: compact it there, or send a message to bring it back first.";

/// Keep an `@` pick (`typed`, as inserted, and its file) once.
pub(crate) fn remember_pick(picks: &mut Vec<(String, PathBuf)>, typed: &str, path: &Path) {
    if !picks.iter().any(|(t, p)| t == typed && p == path) {
        picks.push((typed.to_string(), path.to_path_buf()));
    }
}

/// How `/new` goes for an agent that starts fresh `fresh`, the tab as `s` says.
pub(crate) fn fresh_step(fresh: Fresh, s: &FreshState) -> FreshStep {
    if s.paused {
        return FreshStep::BesideClassic;
    }
    match fresh {
        Fresh::InPlace if s.booting || s.ending || s.restart_waits || s.queued => FreshStep::Hold,
        Fresh::InPlace if s.has_process => FreshStep::Request,
        Fresh::Restart if s.working || s.booting => FreshStep::WaitTurn,
        _ => FreshStep::RestartNow,
    }
}

/// Whether a message waits in the tab: no process yet (`booting`), the last one ending, a restart waiting for the turn,
/// a restart for `/new` waiting (`fresh_restart`), or a fresh session asked for and not there yet (`fresh_session`).
pub(crate) fn holds_sends(
    booting: bool,
    ending: bool,
    restart_waits: bool,
    fresh_restart: bool,
    fresh_session: bool,
) -> bool {
    booting || ending || restart_waits || fresh_restart || fresh_session
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;
