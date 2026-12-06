//! The agent tab's side of fuxx's own `/` commands (M11ay): what this tab knows of its agent (`Abilities`) and running
//! a command with the tab's own menus and actions. Owns: nothing the shared layer decides (`crate::shared_commands`).

use super::{AgentTab, Attachment};
use crate::agent_box::BoxMenu;
use crate::agent_catalog::Lookup;
use crate::agent_lanes::View;
use crate::providers::{Action, AgentCommand, CommandKind, Event, Fresh, Provider};
use crate::shared_commands::{
    Abilities, CompactRoute, PLAN_MODE, Shared, bare, compact_route, offered,
};
use gpui::{App, Context};
use std::path::PathBuf;

/// The command a pick names: fuxx's own, or the agent's (as it is written in the box: `command_text`).
pub(super) enum Picked {
    Shared(crate::shared_commands::Shared),
    Agent(String),
}

impl Picked {
    pub(super) fn typed(&self) -> String {
        match self {
            Picked::Shared(which) => format!("/{}", which.name()),
            Picked::Agent(typed) => typed.clone(),
        }
    }
}

/// How the agent's command `cmd` is written in the box: a skill in the agent's own form (M11ay), else `/name`.
pub fn command_text(cmd: &AgentCommand, provider: &dyn Provider) -> String {
    match cmd.kind {
        CommandKind::Skill => provider.skill_text(&cmd.name),
        _ => format!("/{}", cmd.name),
    }
}

/// The `@`-picked files (as inserted, and their path) still in `text` whose file is there: sent as file references.
pub(super) fn file_refs(text: &str, picked: &[(String, PathBuf)]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for (typed, path) in picked {
        if text.contains(typed.as_str()) && path.is_file() && !out.contains(path) {
            out.push(path.clone());
        }
    }
    out
}

impl AgentTab {
    /// What this tab knows of its agent now: a list still loading (or failed) leaves its answers open.
    pub(crate) fn abilities(&self, cx: &App) -> Abilities {
        let Some(provider) = self.provider else {
            return Abilities::default();
        };
        let ready = match self.catalog_lookup(cx) {
            Lookup::Ready(catalog) => Some(catalog),
            _ => None,
        };
        let modes = provider.info().modes;
        let mode_now = self.mode_now(cx);
        Abilities {
            has_models: ready.as_ref().map(|c| !c.models.is_empty()),
            has_efforts: ready
                .as_ref()
                .map(|_| self.running_model_place(cx).is_some()),
            plan_available: Some(
                modes.iter().any(|m| m.id == PLAN_MODE) && mode_now != Some(PLAN_MODE),
            ),
            many_modes: Some(modes.len() >= 2),
            has_usage: provider.has_usage(),
            fresh: true,
            compacts: self.compact_route(cx).is_some(),
            in_lane: self.view != View::Main,
        }
    }

    /// The shared commands this tab offers now.
    pub(crate) fn offered_now(&self, cx: &App) -> Vec<Shared> {
        offered(&self.abilities(cx))
    }

    /// Run `which`: the box's own menu or action for it.
    pub(crate) fn run_shared(&mut self, which: Shared, cx: &mut Context<Self>) {
        match which {
            Shared::Usage => self.open_usage(cx),
            Shared::Model => self.open_model_menu(None, cx),
            Shared::Effort => {
                let efforts_of = self.running_model_place(cx);
                self.open_model_menu(efforts_of, cx);
            }
            Shared::Plan => self.choose_mode(PLAN_MODE, cx),
            Shared::Mode => self.open_menu(BoxMenu::Mode, cx),
            Shared::New | Shared::Clear => self.start_fresh(which, cx),
            Shared::Compact => match self.compact_route(cx) {
                Some(CompactRoute::Action) => self.request(Shared::Compact, Action::Compact, cx),
                Some(CompactRoute::Text) => self.send(format!("/{}", which.name()), cx),
                None => {}
            },
        }
    }

    /// How `/compact` reaches this agent: its own request, or its own listed `compact` as a message.
    fn compact_route(&self, cx: &App) -> Option<CompactRoute> {
        let provider = self.provider?;
        let lists = match self.catalog_lookup(cx) {
            Lookup::Ready(catalog) => catalog
                .commands
                .iter()
                .any(|c| c.kind == CommandKind::Command && c.name == Shared::Compact.name()),
            _ => false,
        };
        compact_route(provider.compacts(), lists)
    }

    /// `/new`, `/clear`: a fresh conversation, after what is on its way to the agent. In place (a new session, or the
    /// agent's own `/clear`), or by a restart without resume once the turn ends.
    fn start_fresh(&mut self, which: Shared, cx: &mut Context<Self>) {
        let Some(provider) = self.provider else {
            return;
        };
        if self.paused {
            return;
        }
        match provider.fresh() {
            Fresh::InPlace if self.process.is_some() || self.no_process => {
                self.request(which, Action::NewConversation, cx)
            }
            Fresh::Restart if self.working() => {
                self.fresh_waits = true;
                cx.notify();
            }
            _ => self.restart_fresh(cx),
        }
    }

    /// The agent starts again on a new conversation, the chat cleared.
    pub(super) fn restart_fresh(&mut self, cx: &mut Context<Self>) {
        self.fresh_waits = false;
        self.start.resume = None;
        self.on_events(vec![Event::Cleared], cx);
        if !self.no_process {
            self.spawn_process(None, cx);
        }
    }

    /// `action` for `which` to the running agent, or held in its place behind the messages waiting for the process.
    fn request(&mut self, which: Shared, action: Action, cx: &mut Context<Self>) {
        if self.booting || self.ending || self.restart_waits(cx) {
            self.queued
                .push((format!("/{}", which.name()), Vec::new(), None));
        } else {
            self.write(&action);
        }
        cx.notify();
    }

    /// The agent's own request a held line stands for (`request`'s).
    pub(super) fn held_action(&self, text: &str, attachments: &[Attachment]) -> Option<Action> {
        let provider = self.provider?;
        if !attachments.is_empty() {
            return None;
        }
        match bare(text, &[Shared::New, Shared::Clear, Shared::Compact])? {
            Shared::New | Shared::Clear if provider.fresh() == Fresh::InPlace => {
                Some(Action::NewConversation)
            }
            Shared::Compact if provider.compacts() => Some(Action::Compact),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "agent_shared_tests.rs"]
mod tests;
