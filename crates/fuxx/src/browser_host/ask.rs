//! From a browser tab to an agent tab (Browser 1): who its Ask goes to, a picked part of its page into that agent's box, as
//! a chip, and its comments, sent on your press. Must not: send what was asked about; you do, from the box.

use gpui::{AppContext, Context, SharedString, Window};

use crate::agent_tab::{Attachment, PageChip, pasted_dir};
use crate::code_ask::ask_words;
use crate::workspace::Workspace;
use fuxx_agent::providers;
use fuxx_browser::message::PagePart;
use fuxx_browser_ui::tab::{Asks, PageSend, SendTo};
use fuxx_workspace::model::TabId;

impl Workspace {
    /// Who can be asked from browser tab `tab` (no one on another host), and the folder its page's code is looked for in:
    /// its workspace's.
    pub(crate) fn browser_asks(&self, tab: TabId) -> Asks {
        let Some((ws, _)) = self.model.locate(tab) else {
            return Asks::default();
        };
        let Some(words) = ask_words(self.ask_target(ws)) else {
            return Asks::default();
        };
        let able = self.ask_tabs(ws).into_iter().filter(|(_, able)| *able);
        Asks {
            words: Some(words.into()),
            folder: self.workspace_project(ws),
            agents: able.map(|(tab, _)| (tab, self.agent_name(tab))).collect(),
            to: self.ask_pick(ws),
        }
    }

    /// Agent tab `tab`'s name, as the `@tab:` list has it.
    fn agent_name(&self, tab: TabId) -> SharedString {
        match self.calls.handle(tab) {
            Some(handle) => handle.into(),
            None => self.agent_provider(tab).unwrap_or("agent").into(),
        }
    }

    /// Send was pressed in a card of browser tab `from`: `comments` go to the agent tab they are for as one message, its
    /// box and what you look at as they are. A new agent tab opens as Ask's does. The browser tab hears how it went.
    pub(crate) fn send_comments(
        &mut self,
        from: TabId,
        comments: PageSend,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some((ws, pane)), Some(page)) =
            (self.model.locate(from), self.browser_tab(from).cloned())
        else {
            return;
        };
        let PageSend { to, text, parts } = comments;
        let to = match to {
            SendTo::Tab(tab) => Some(tab).filter(|tab| self.model.locate(*tab).is_some()),
            SendTo::New => {
                let tab = self.new_agent_tab(pane, self.ask_provider(ws), window, cx);
                // Its view, else made on the next frame.
                self.make_missing_views(window, cx);
                tab
            }
        };
        let provider = to.and_then(|tab| providers::by_name(self.agent_provider(tab)?));
        let (Some(to), Some(provider)) = (to, provider) else {
            page.update(cx, |page, _| page.not_sent_closed());
            return;
        };
        let made = cx.background_spawn(async move {
            let made = parts
                .into_iter()
                .map(|part| PageChip::make(part, provider, &pasted_dir()));
            made.collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let made = made.await;
            // The window may be gone.
            let _ = this.update(cx, |this, cx| {
                let Some(slot) = this.agents.slot(to) else {
                    page.update(cx, |page, _| page.not_sent_closed());
                    return;
                };
                let view = slot.view.clone();
                let (chips, notes): (Vec<_>, Vec<_>) = made.into_iter().unzip();
                view.update(cx, |view, cx| {
                    view.send_apart(text, chips.into_iter().map(Attachment::Page).collect(), cx);
                    for note in notes.into_iter().flatten() {
                        view.notice(note, cx);
                    }
                });
                page.update(cx, |page, cx| page.sent(cx));
            });
        })
        .detach();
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
