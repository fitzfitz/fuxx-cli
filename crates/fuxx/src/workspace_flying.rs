//! The Workspace's side of Flying fuxx (M11bh): `/flying-fuxx` turning a tab remote and back (before pairing it opens
//! Settings → Remote), what a remote tab tells the Workspace passed on to the core (a turn ended; an ask came or went;
//! a new conversation; a new title), its closing (watched on its view's release, whatever closed it), and the tab's
//! view as the phone reads it. `flying` holds the remote tabs (each with its release watch); the ✈ marks read it.

use crate::agent_tab::AgentTabEvent;
use crate::workspace::Workspace;
use fuxx_base::ids::TabId;
use fuxx_remote::TabView;
use fuxx_term::status::Status;
use gpui::{App, Context, Window};

const REMOTE_ON: &str = "✈ Remote on: this tab has its own topic in your Telegram group. /flying-fuxx again turns it off.";
const REMOTE_OFF: &str = "✈ Remote off.";

impl Workspace {
    /// `/flying-fuxx` in `tab`: remote on, or off when it is on.
    pub(crate) fn flying_toggle(
        &mut self,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !crate::flying_fuxx::paired(cx) {
            self.open_preferences_at(crate::preferences::Section::Remote, window, cx);
            return;
        }
        let Some(view) = self.agents.get(&tab).map(|slot| slot.view.clone()) else {
            return;
        };
        let on = !self.flying.contains_key(&tab);
        if on {
            let Some(seen) = self.flying_view(tab, cx) else {
                return;
            };
            crate::flying_fuxx::with_remote(cx, |remote, _| {
                (remote.tab_on(tab, &seen.title, &seen.agent), ())
            });
            let watch = cx.observe_release(&view, move |this: &mut Workspace, _, cx| {
                this.flying_closed(tab, cx)
            });
            self.flying.insert(tab, watch);
            self.flying_observe(tab, cx);
        } else {
            self.flying.remove(&tab);
            crate::flying_fuxx::with_remote(cx, |remote, _| (remote.tab_off(tab), ()));
        }
        view.update(cx, |t, cx| {
            t.notice(if on { REMOTE_ON } else { REMOTE_OFF }.into(), cx)
        });
        cx.notify();
    }

    /// What remote tab `tab` told the Workspace, passed on to the core.
    pub(crate) fn flying_after(
        &mut self,
        tab: TabId,
        event: &AgentTabEvent,
        cx: &mut Context<Self>,
    ) {
        if !self.flying.contains_key(&tab) {
            return;
        }
        match event {
            AgentTabEvent::TurnEnded
            | AgentTabEvent::Status {
                status: Status::Done,
                live: true,
            } => {
                if let Some(end) = self
                    .agents
                    .get(&tab)
                    .map(|slot| slot.view.read(cx).turn_end())
                {
                    crate::flying_fuxx::with_remote(cx, |remote, _| {
                        (remote.turn_ended(tab, end), ())
                    });
                }
                self.flying_observe(tab, cx);
            }
            AgentTabEvent::Status { .. }
            | AgentTabEvent::Question { .. }
            | AgentTabEvent::Conversation(_) => self.flying_observe(tab, cx),
            AgentTabEvent::Title(_) => self.flying_renamed(tab, cx),
            _ => {}
        }
    }

    /// Remote tab `tab` was renamed (by you, or by its first message): its topic follows.
    pub(crate) fn flying_renamed(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if !self.flying.contains_key(&tab) {
            return;
        }
        if let Some(seen) = self.flying_view(tab, cx) {
            crate::flying_fuxx::with_remote(cx, |remote, _| {
                (remote.tab_renamed(tab, &seen.title, &seen.agent), ())
            });
        }
    }

    /// Remote tab `tab` closed: its topic says so and closes.
    fn flying_closed(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if self.flying.remove(&tab).is_some() {
            crate::flying_fuxx::with_remote(cx, |remote, _| (remote.tab_closed(tab), ()));
        }
    }

    /// The core sees what `tab` shows now: a new ask becomes a card; one gone edits its card.
    fn flying_observe(&self, tab: TabId, cx: &mut Context<Self>) {
        if let Some(seen) = self.flying_view(tab, cx) {
            crate::flying_fuxx::with_remote(cx, |remote, _| (remote.observe(tab, &seen), ()));
        }
    }

    /// `tab` as the phone reads it, with its title and how long it has been in its state.
    pub(crate) fn flying_view(&self, tab: TabId, cx: &App) -> Option<TabView> {
        let slot = self.agents.get(&tab)?;
        let mut view = slot.view.read(cx).remote_view(cx);
        view.title = self.agent_title(tab).to_string();
        view.for_secs = slot.standing.since.elapsed().as_secs();
        Some(view)
    }
}
