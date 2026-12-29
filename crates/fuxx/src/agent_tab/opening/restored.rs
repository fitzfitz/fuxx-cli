//! Which restored tabs rest, and opening those that come on screen.

use std::collections::HashSet;
use std::time::Duration;

use fuxx_workspace::model::{Model, TabId};
use gpui::Context;

use crate::agent_tab::tab_item::{AgentData, agent_of};
use crate::workspace::Workspace;

/// How long a resting tab is on screen before it starts, so stepping past it starts nothing.
const SHOWN_FOR: Duration = Duration::from_millis(300);

/// The agent tabs of the restored `model` that rest until they are opened.
pub(crate) fn resting(model: &Model) -> HashSet<TabId> {
    let agents = (model.tabs()).filter_map(|t| Some((t.id, agent_of(t.data.as_ref())?)));
    agents
        .filter(|(_, agent)| rests(agent))
        .map(|(tab, _)| tab)
        .collect()
}

/// One saved by an older fuxx doesn't say where its agent worked: its chat has to come in for the Worktrees tab to know.
fn rests(agent: &AgentData) -> bool {
    agent.conversation.is_none() || agent.worked.is_some()
}

impl Workspace {
    /// Agent tab `tab` came on screen: a resting one starts, if it stays there.
    pub(crate) fn open_if_it_stays(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if !(self.agents.slot(tab)).is_some_and(|slot| slot.view.read(cx).rests_unopened()) {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHOWN_FOR).await;
            this.update(cx, |this, cx| {
                if let Some(slot) = this.agents.slot(tab)
                    && this.agents.is_shown(tab)
                {
                    slot.view.clone().update(cx, |view, cx| view.open(cx));
                }
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
#[path = "restored_tests.rs"]
mod tests;
