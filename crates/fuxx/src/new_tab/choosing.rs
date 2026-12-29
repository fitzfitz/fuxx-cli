//! What the + menu and the New Tab page do alike: a search box over the choices (`MenuModel`), listed again as you type
//! and as late answers come. Must not: draw, or know which of the two it is in.

use fuxx_ui::components::name_input::NameInput;
use gpui::{App, Entity};

use super::agents::history_for;
use super::model::{AgentRow, MenuModel, NewTabPlan};
use super::results::{Sources, TabEntry, results};
use crate::agent_detect::Found;

pub struct Choosing {
    pub input: Entity<NameInput>,
    pub model: MenuModel,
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
        agents: Vec<AgentRow>,
        commands: Vec<String>,
        plan: &NewTabPlan,
        tabs: Vec<TabEntry>,
        files: bool,
    ) -> Self {
        Self {
            input,
            model: MenuModel::new(agents, plan),
            commands,
            tabs,
            files,
        }
    }

    /// The box changed: its rows again, only when the query did (a caret move notifies too). Whether it did.
    pub fn query_changed(&mut self, cx: &mut App) -> bool {
        let text = self.input.read(cx).text();
        let query = if text.trim().is_empty() { "" } else { text };
        if query == self.model.query {
            return false;
        }
        self.relist(cx);
        true
    }

    /// The rows again for what is typed (the browser history came).
    pub fn relist(&mut self, cx: &mut App) {
        let text = self.input.read(cx).text().to_string();
        let lines = if text.trim().is_empty() {
            Vec::new()
        } else {
            let history = history_for(&text, cx);
            results(
                &text,
                &Sources {
                    agents: &self.model.agents,
                    tabs: &self.tabs,
                    history: &history,
                    files: self.files,
                },
            )
        };
        self.model.set_results(&text, lines);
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
