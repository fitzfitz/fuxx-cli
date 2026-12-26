//! Each tab's handle as the window keeps it: named by its first message, renamed from its tab's box or by `/rename`,
//! saved with the tab. Which names are free is `fuxx_calls::names`'s. Must not: route anything by a name.

use fuxx_calls::names::Taken;
use fuxx_workspace::model::TabId;
use gpui::Context;

use super::TabCalls;
use crate::agent_tab::tab_item::AgentData;
use crate::workspace::Workspace;

impl TabCalls {
    /// `tab`'s handle; none for a tab that isn't an agent's.
    pub(crate) fn handle(&self, tab: TabId) -> Option<&str> {
        self.names.of(tab)
    }
}

impl Workspace {
    /// `tab`'s handle from the first message that can name it, once, saved with the tab.
    pub(super) fn name_tab(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if !self.calls.names.unnamed(tab) {
            return;
        }
        let Some(view) = self.agents.slot(tab).map(|slot| slot.view.clone()) else {
            return;
        };
        let names = &mut self.calls.names;
        if view
            .read(cx)
            .messages()
            .any(|said| names.first_message(tab, said))
        {
            self.handle_changed(tab, cx);
        }
    }

    /// Your name for agent tab `tab`, made into a handle; one with nothing usable in it gives the automatic one back.
    pub(crate) fn rename_handle(
        &mut self,
        tab: TabId,
        name: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), Taken> {
        self.calls.names.rename(tab, name)?;
        self.handle_changed(tab, cx);
        self.flying_renamed(tab, cx);
        Ok(())
    }

    /// `/rename <name>` in `tab`'s box: done, and the line goes; or why not, and it stays.
    pub(crate) fn rename_from_box(&mut self, tab: TabId, name: &str, cx: &mut Context<Self>) {
        let renamed = self.rename_handle(tab, name, cx);
        if let Some(view) = self.agents.slot(tab).map(|slot| slot.view.clone()) {
            view.update(cx, |view, cx| match renamed {
                Ok(()) => view.clear_box(cx),
                Err(taken) => view.notice(taken.to_string(), cx),
            });
        }
    }

    /// Saved with the tab, and shown wherever it is: the bar, the calls it has waiting in other tabs, the pills that
    /// name it.
    fn handle_changed(&mut self, tab: TabId, cx: &mut Context<Self>) {
        let saved = self.calls.names.saved(tab);
        if let Some(data) = self.model.data_of_mut::<AgentData>(tab) {
            (data.handle, data.renamed) = (saved.auto, saved.yours);
            self.save();
        }
        let tabs: Vec<TabId> = self.agents.slots().map(|(tab, _)| tab).collect();
        for other in tabs {
            self.show_waiting(other, cx);
        }
        self.tell_pills(tab, cx);
        cx.notify();
    }

    /// Every box with a pill of `tab` shows its name of now (a closed tab has none), and the `@tab:` lists follow.
    pub(super) fn tell_pills(&self, tab: TabId, cx: &mut Context<Self>) {
        let now = self.calls.handle(tab);
        let views: Vec<_> = self.agents.slots().map(|(_, s)| s.view.clone()).collect();
        for view in views {
            view.update(cx, |view, cx| view.tab_renamed(tab, now, cx));
        }
        self.tell_open_tabs(cx);
    }
}
