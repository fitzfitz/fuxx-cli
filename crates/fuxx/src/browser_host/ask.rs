//! From a browser tab to an agent tab (Browser 1): who its Ask goes to, and a picked part of its page into that agent's
//! box, as a chip. Must not: send anything; you do, from the box.

use std::path::PathBuf;

use gpui::{AppContext, Context, SharedString, Window};

use crate::agent_tab::{Attachment, PageChip, pasted_dir};
use crate::code_ask::ask_words;
use crate::workspace::Workspace;
use fuxx_agent::providers;
use fuxx_browser::message::PagePart;
use fuxx_workspace::model::TabId;

impl Workspace {
    /// What browser tab `tab`'s Ask says (`ask_words`; none on another host), and the folder its page's code is looked
    /// for in: its workspace's.
    pub(crate) fn browser_ask(&self, tab: TabId) -> (Option<SharedString>, Option<PathBuf>) {
        let Some((ws, _)) = self.model.locate(tab) else {
            return (None, None);
        };
        let ask = ask_words(self.ask_target(ws)).map(SharedString::from);
        (ask, self.workspace_project(ws))
    }

    /// Ask was pressed in browser tab `from` with `part` picked: it goes into the box of the agent tab a file tab's Ask
    /// would go to, that tab shown with the keyboard in its box. Nothing on another host.
    pub(crate) fn ask_page(
        &mut self,
        from: TabId,
        part: PagePart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((ws, _)) = self.model.locate(from) else {
            return;
        };
        let Some(provider) = providers::by_name(self.ask_provider(ws)) else {
            return;
        };
        let made =
            cx.background_spawn(async move { PageChip::make(part, provider, &pasted_dir()) });
        cx.spawn_in(window, async move |this, cx| {
            let (chip, note) = made.await;
            // The window may be gone.
            let _ = this.update_in(cx, |this, window, cx| {
                let tab = this.attach_to_agent(from, Attachment::Page(chip), window, cx);
                let (Some(tab), Some(note)) = (tab, note) else {
                    return;
                };
                // A tab just made has no view until the next frame, and it is the one to say it.
                this.make_missing_views(window, cx);
                if let Some(slot) = this.agents.slot(tab) {
                    let view = slot.view.clone();
                    view.update(cx, |view, cx| view.notice(note, cx));
                }
            });
        })
        .detach();
    }
}
