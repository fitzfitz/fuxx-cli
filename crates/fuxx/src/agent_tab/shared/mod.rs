//! The agent tab's side of fuxx's own `/` commands (M11ay): what this tab knows of its agent (`Abilities`) and running
//! a command with the tab's own menus and actions. Owns: nothing the shared layer decides (`crate::shared_commands`).

use super::AgentTab;
use crate::agent_box::BoxMenu;
use crate::agent_catalog::Lookup;
use crate::shared_commands::{
    Abilities, CompactRoute, PLAN_MODE, Shared, compact_route, offered, with_words,
};
use fuxx_agent::agent_lanes::View;
use fuxx_agent::providers::{Action, CommandKind, Event};
use gpui::{App, Context};

mod steps;
pub(crate) use steps::*;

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
            Shared::Rename => cx.emit(super::AgentTabEvent::Rename(None)),
            Shared::FlyingFuxx => cx.emit(super::AgentTabEvent::Flying),
            Shared::Compact => match self.compact_now(cx) {
                Some(CompactStep::Request) => self.request(Shared::Compact, Action::Compact, cx),
                Some(CompactStep::Text) => self.send(format!("/{}", which.name()), cx),
                Some(CompactStep::InClassic) => self.notice(COMPACT_IN_CLASSIC.into(), cx),
                None => {}
            },
        }
    }

    /// Whether `text` is `/rename` with a name, which the Workspace is asked for (it knows every tab's).
    pub(super) fn ask_rename(&self, text: &str, cx: &mut Context<Self>) -> bool {
        let asked = with_words(text, &self.offered_now(cx)).map(|(_, name)| name.to_string());
        let asks = asked.is_some();
        if asks {
            cx.emit(super::AgentTabEvent::Rename(asked));
        }
        asks
    }

    /// The box emptied: what it said is done.
    pub(crate) fn clear_box(&mut self, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |c, cx| c.set_text(String::new(), cx));
    }

    /// How `/compact` goes in this tab now (`None`: this agent has no compact).
    pub(crate) fn compact_now(&self, cx: &App) -> Option<CompactStep> {
        compact_step(self.compact_route(cx), self.paused)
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
        self.open(cx);
        self.apply_held(cx);
        let state = FreshState {
            paused: self.paused,
            booting: self.starts_up(),
            ending: self.ending,
            restart_waits: self.restart_waits(cx),
            queued: !self.queued.is_empty(),
            has_process: self.process.is_some() || self.no_process,
            working: self.working(),
        };
        match fresh_step(provider.fresh(), &state) {
            FreshStep::Hold | FreshStep::Request => {
                self.request(which, Action::NewConversation, cx)
            }
            FreshStep::WaitTurn => {
                self.fresh = FreshWait::Turn;
                cx.notify();
            }
            FreshStep::RestartNow => self.restart_fresh(cx),
            FreshStep::BesideClassic => {
                self.paused = false;
                self.restart_fresh(cx);
            }
        }
    }

    /// Whether a message sent now waits in the tab (the process isn't there, a restart or a fresh start is coming).
    pub(super) fn holds(&self, cx: &App) -> bool {
        holds_sends(
            self.starts_up(),
            self.ending,
            self.restart_waits(cx),
            self.fresh == FreshWait::Turn,
            self.fresh == FreshWait::Session && self.process.is_some(),
        ) || self.held_for_update(cx)
    }

    /// Something is to go to the agent: an ended or failed one starts again on its conversation first. True: it waits.
    pub(super) fn waits_to_go(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.holds(cx) && self.process.is_none() && !self.no_process {
            let resume = self.conversation_id();
            self.spawn_process(resume, cx);
        }
        self.holds(cx)
    }

    /// `event` came: true when it ends the wait for the fresh session a `/new` asked for (`ends_fresh_wait`; what
    /// waited for it goes).
    pub(super) fn fresh_arrived(&mut self, event: &Event) -> bool {
        let asked = self.fresh == FreshWait::Session && ends_fresh_wait(event);
        if asked {
            self.fresh = FreshWait::None;
        }
        asked
    }

    /// Whether a fresh conversation asked for is still to come: at the turn's end, or from the running agent.
    pub(super) fn fresh_coming(&self) -> bool {
        match self.fresh {
            FreshWait::None => false,
            FreshWait::Turn => true,
            FreshWait::Session => self.process.is_some() || self.no_process,
        }
    }

    /// A new process: a fresh session asked of the old one won't come.
    pub(super) fn fresh_respawned(&mut self) {
        if self.fresh == FreshWait::Session {
            self.fresh = FreshWait::None;
        }
    }

    /// The history is shown and the process started: a restart for `/new` asked while it booted, then what waited.
    pub(super) fn after_boot(&mut self, cx: &mut Context<Self>) {
        if self.fresh == FreshWait::Turn && !self.working() {
            self.restart_fresh(cx);
        }
        if !self.queued.is_empty() {
            self.flush_queued();
            self.after_change(true, cx);
        }
    }

    /// The agent starts again on a new conversation, the chat cleared.
    pub(crate) fn restart_fresh(&mut self, cx: &mut Context<Self>) {
        self.fresh = FreshWait::None;
        self.start.resume = None;
        self.forget_branch();
        self.no_chat_comes(cx);
        self.on_events(vec![Event::Cleared], cx);
        // What was picked and held starts with it (the chore after M11ba).
        self.start_with_waiting(false, cx);
        if !self.no_process {
            self.spawn_process(None, cx);
        }
    }

    /// `action` for `which` to the running agent, or held in its place behind the messages waiting for the process.
    fn request(&mut self, which: Shared, action: Action, cx: &mut Context<Self>) {
        self.open(cx);
        self.apply_held(cx);
        let held = !self.queued.is_empty()
            || self.holds(cx)
            || self.wake_first(cx)
            || self.waits_to_go(cx);
        if held {
            self.queued.push((
                format!("/{}", which.name()),
                Vec::new(),
                HeldTo::Shared(which),
            ));
        } else {
            if action == Action::NewConversation {
                self.fresh = FreshWait::Session;
            }
            self.write(&action);
        }
        cx.notify();
    }

    /// Send what waited for the process (booting, or the last one ending), and for the chat the agent tells first. A held `/new`, `/clear` or `/compact` goes
    /// as the agent's own request in its place; after a fresh session asked for, the rest waits for it.
    pub(super) fn flush_queued(&mut self) {
        let fresh = self.fresh == FreshWait::Session && self.process.is_some();
        if self.start_is_held() || self.chat_due() || fresh {
            return;
        }
        let mut queued = std::mem::take(&mut self.queued).into_iter();
        while let Some((text, attachments, to)) = queued.next() {
            if !matches!(to, HeldTo::Shared(_)) {
                self.say_to(text, attachments, to.lane());
                continue;
            }
            let provider = self.provider;
            let Some(action) = provider.and_then(|p| held_request(&to, p.fresh(), p.compacts()))
            else {
                continue;
            };
            self.write(&action);
            if action == Action::NewConversation && self.process.is_some() {
                self.fresh = FreshWait::Session;
                self.queued.extend(queued);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
