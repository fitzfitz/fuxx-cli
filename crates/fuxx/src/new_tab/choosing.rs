//! What the + menu and the New Tab page do alike: a search box over the choices (`MenuModel`), listed again as you type
//! and as late answers come. Must not: draw, or know which of the two it is in.

use fuxx_ui::components::name_input::NameInput;
use gpui::{App, Entity};

use super::agents::history_for;
use super::model::{AgentRow, MenuModel, NewTabPlan};
use super::results::{Line, Order, Sources, TabEntry, results};
use crate::agent_detect::Found;

pub struct Choosing {
    pub input: Entity<NameInput>,
    pub model: MenuModel,
    order: Order,
    /// The presets' commands its agents were made for (PATH answers for others are dropped).
    commands: Vec<String>,
    /// The open tabs, as they were when it was last looked at.
    pub tabs: Vec<TabEntry>,
    /// The workspace is on this Mac: a files row.
    files: bool,
}

impl Choosing {
    pub fn new(
        input: Entity<NameInput>,
        model: MenuModel,
        order: Order,
        commands: Vec<String>,
        tabs: Vec<TabEntry>,
        files: bool,
    ) -> Self {
        Self {
            input,
            model,
            order,
            commands,
            tabs,
            files,
        }
    }

    /// The box changed: its rows again, only when the query did (a caret move notifies too). Whether it did.
    pub fn query_changed(&mut self, cx: &mut App) -> bool {
        let text = self.input.read(cx).text().to_string();
        let query = if text.trim().is_empty() { "" } else { &text };
        if query == self.model.query {
            return false;
        }
        let lines = self.lines(query, cx);
        self.model.set_results(query, lines);
        true
    }

    /// The rows again for the same query (the browser history came, a tab closed). On the page what you moved to stays
    /// chosen; the menu lights the first, as it always has.
    pub fn relist(&mut self, cx: &mut App) {
        let query = self.input.read(cx).text().to_string();
        let lines = self.lines(&query, cx);
        match self.order {
            Order::Page if !lines.is_empty() => self.model.set_late_results(lines),
            _ => self.model.set_results(&query, lines),
        }
    }

    /// The presets are these now (the page's; `relist` after it).
    pub fn set_agents(&mut self, agents: Vec<AgentRow>, commands: Vec<String>, plan: &NewTabPlan) {
        self.commands = commands;
        self.model.set_agents(agents, plan);
    }

    fn lines(&self, query: &str, cx: &mut App) -> Vec<Line> {
        if query.trim().is_empty() {
            return Vec::new();
        }
        let history = history_for(query, cx);
        let sources = Sources {
            agents: &self.model.agents,
            tabs: &self.tabs,
            history: &history,
            files: self.files,
            last: &self.model.last,
            order: self.order,
        };
        results(query, &sources)
    }

    /// The PATH answers for `commands` came; whether they are its agents'.
    pub fn set_found(&mut self, commands: &[String], found: &[Found]) -> bool {
        let ours = commands == self.commands;
        if ours {
            self.model.set_found(found);
        }
        ours
    }
}
