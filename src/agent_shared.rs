//! The agent tab's side of fuxx's own `/` commands (M11ay): what this tab knows of its agent (`Abilities`) and running
//! a command with the tab's own menus and actions. Owns: nothing the shared layer decides (`crate::shared_commands`).

use super::AgentTab;
use crate::agent_box::BoxMenu;
use crate::agent_catalog::Lookup;
use crate::agent_lanes::View;
use crate::shared_commands::{Abilities, PLAN_MODE, Shared, offered};
use gpui::{App, Context};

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
            fresh: false,
            compacts: false,
            in_lane: self.view != View::Main,
        }
    }

    /// The shared commands this tab offers now.
    pub(crate) fn offered_now(&self, cx: &App) -> Vec<Shared> {
        offered(&self.abilities(cx))
    }

    /// Run `which`: the box's own menu or action for it; nothing is sent to the agent.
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
            // Not offered until Task 2 builds them.
            Shared::New | Shared::Clear | Shared::Compact => {}
        }
    }
}
