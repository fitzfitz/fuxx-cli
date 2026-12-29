//! The ports' part of the window (M11bc): the chip's click, and the rows made from each read's
//! listeners (`resources_watch` runs the `lsof` with the sample).

use gpui::{App, Context};

use super::ports_rows::port_rows;
use crate::workspace::Workspace;
use fuxx_term::procs::Listener;

impl Workspace {
    /// Each agent tab's agent process and the agent's name (the tab's): the ports' Stop rule
    /// knows an agent's own helpers by them.
    fn agent_roots(&self, cx: &App) -> Vec<(u32, String)> {
        let name = |tab| {
            let agent = self
                .model
                .data_of::<crate::agent_tab::tab_item::AgentData>(tab)?;
            Some(agent.provider.clone())
        };
        (self.agents.slots())
            .filter_map(|(tab, slot)| Some((slot.view.read(cx).agent_pid()?, name(tab)?)))
            .collect()
    }

    /// The status bar's ports chip was clicked: the ports popover opens or closes (the resources
    /// one closes).
    pub(crate) fn toggle_ports(&mut self, cx: &mut Context<Self>) {
        let open = !self.ports.open();
        self.ports.set_open(open);
        if open {
            self.resources.set_open(false);
            self.colour_spaces();
        }
        cx.notify();
    }

    /// The ports' rows from `found` (one `lsof` with the sample just taken; none: it failed and
    /// the last rows stay) over that sample.
    pub(super) fn note_ports(&mut self, found: Option<Vec<Listener>>, cx: &App) {
        let (Some(found), Some(sample)) = (found, self.resources.sample()) else {
            return;
        };
        let roots = self.resource_roots(cx);
        let rows = port_rows(&found, sample, &roots, &self.agent_roots(cx));
        self.ports.take(rows);
    }
}
