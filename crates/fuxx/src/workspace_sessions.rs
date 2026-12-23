//! The workspace's reach to a recorded session (the Agents panel redesign, chore 2026-12-21; spec
//! `docs/superpowers/specs/2026-12-21-agents-panel-redesign-design.md`, goals 3 and 6): which tab shows it — an agent
//! tab, else a terminal opened as its classic view from the panel (`session_classics`) — in this window or another;
//! Go to tab shows it (else resumes it); Open in Classic View runs the tab's own, shows the terminal there is, or opens
//! a terminal on the session's resume command once nothing else holds it.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::{App, Context, Window};

use crate::layout_model::TabId;
use crate::restore::{Launch, SavedSession};
use crate::workspace::{At, Opened, Workspace};
use crate::workspace_agent::{
    Classic, Holder, bad_id_notice, classic_command, conversation_holder,
};
use fuxx_agent::presets::Preset;
use fuxx_agent::providers;

/// What the panel says when another process already runs the session.
pub(crate) const HELD: &str =
    "Another process already runs this session, so no classic view opened.";

/// What shows a session in a window: an agent tab, else a terminal opened as its classic view (`sN`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    Agent(TabId),
    Classic(u64),
}

/// Where session `id` shows among `agent_tabs` (each tab's session) and `classics` (a classic view's terminal per
/// session; `live`: that terminal is still there): an agent tab first.
pub(crate) fn reach_of(
    agent_tabs: &[(TabId, String)],
    classics: &HashMap<String, u64>,
    live: impl Fn(u64) -> bool,
    id: &str,
) -> Option<Reach> {
    if let Some((tab, _)) = agent_tabs.iter().find(|(_, s)| s == id) {
        return Some(Reach::Agent(*tab));
    }
    classics
        .get(id)
        .copied()
        .filter(|&sid| live(sid))
        .map(Reach::Classic)
}

impl Workspace {
    /// Where session `id` shows in this window.
    fn reach(&self, id: &str, cx: &App) -> Option<Reach> {
        let tabs = self.agent_conversation_tabs(cx);
        reach_of(
            &tabs,
            &self.session_classics,
            |sid| self.index_of(sid).is_some(),
            id,
        )
    }

    /// Every session a tab of this window shows: its agent tabs', and its live classic terminals' from the panel.
    pub(crate) fn open_session_ids(&self, cx: &App) -> Vec<String> {
        let mut ids = self.agent_conversations(cx);
        ids.extend(
            self.session_classics
                .iter()
                .filter(|(_, sid)| self.index_of(**sid).is_some())
                .map(|(id, _)| id.clone()),
        );
        ids
    }

    /// Shows `reach`: its tab, pane and workspace get the focus.
    fn show_reach(&mut self, reach: Reach, window: &mut Window, cx: &mut Context<Self>) {
        match reach {
            Reach::Agent(tab) => self.select_tab(tab, window, cx),
            Reach::Classic(sid) => {
                if let Some(index) = self.index_of(sid) {
                    self.select(index, window, cx);
                }
            }
        }
    }

    /// The classic terminals closed since: forgotten (outside drawing).
    fn forget_closed_classics(&mut self) {
        let gone: Vec<String> = self
            .session_classics
            .iter()
            .filter(|(_, sid)| self.index_of(**sid).is_none())
            .map(|(id, _)| id.clone())
            .collect();
        for id in gone {
            self.session_classics.remove(&id);
        }
    }

    /// Another fuxx window that shows session `id`: it comes forward, then `then` runs there with its reach.
    fn in_other_window(
        &self,
        id: &str,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Workspace, Reach, &mut Window, &mut Context<Workspace>) + 'static,
    ) -> bool {
        let own = window.window_handle().window_id();
        let found = cx
            .windows()
            .into_iter()
            .filter(|w| w.window_id() != own)
            .filter_map(|w| w.downcast::<Workspace>())
            .find_map(|w| {
                let reach = w.read(cx).ok()?.reach(id, cx)?;
                Some((w, reach))
            });
        let Some((handle, reach)) = found else {
            return false;
        };
        cx.defer(move |cx| {
            let _ = handle.update(cx, |ws, window, cx| {
                window.activate_window();
                cx.activate(true);
                then(ws, reach, window, cx);
            });
        });
        true
    }

    /// Go to tab (the panel's open row, its menu's Go to Tab): the tab that shows session `id`, here or in another
    /// window; none any more (closed meanwhile): it resumes.
    pub(crate) fn go_to_session(
        &mut self,
        agent: &str,
        project: PathBuf,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.forget_closed_classics();
        if let Some(reach) = self.reach(&id, cx) {
            self.show_reach(reach, window, cx);
            return;
        }
        if self.in_other_window(&id, window, cx, |ws, reach, window, cx| {
            ws.show_reach(reach, window, cx)
        }) {
            return;
        }
        self.resume_session(agent, project, id, window, cx);
    }

    /// Open in Classic View on session `id`: an agent tab's own (`open_classic`); a classic terminal there is, shown;
    /// else, once no other process holds it, a terminal tab in the focused pane on its resume command, with its account.
    pub(crate) fn open_session_classic(
        &mut self,
        agent: &str,
        project: PathBuf,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.forget_closed_classics();
        if let Some(reach) = self.reach(&id, cx) {
            self.classic_at(reach, window, cx);
            return;
        }
        if self.in_other_window(&id, window, cx, |ws, reach, window, cx| {
            ws.classic_at(reach, window, cx)
        }) {
            return;
        }
        let Some(provider) = providers::by_name(agent) else {
            return;
        };
        let Some(command) = classic_command(provider, &id) else {
            self.tell_sessions(bad_id_notice(provider.info().label), cx);
            return;
        };
        let env = crate::agent_sessions::entries(cx)
            .into_iter()
            .find(|e| e.id == id && e.agent == agent)
            .map(|e| e.env)
            .unwrap_or_default();
        let command = crate::accounts::with_env(&env, &command);
        let name = provider.info().name.to_string();
        if !self.session_classic_opening.insert(id.clone()) {
            return;
        }
        self.with_ps(window, cx, move |this, table, window, cx| {
            let held = conversation_holder(table.as_deref(), provider, &id, &[], &Classic::Closed);
            let pane = this.model.focused_pane();
            let Some(pane) = pane.filter(|_| held == Holder::Free) else {
                this.session_classic_opening.remove(&id);
                if held != Holder::Free {
                    this.tell_sessions(HELD.into(), cx);
                }
                return;
            };
            let project = (this.places.home.as_ref() != Some(&project)).then_some(project);
            let launch = Launch {
                saved: SavedSession {
                    project,
                    preset: Some(Preset { name, command }),
                    ..Default::default()
                },
                run_preset: true,
            };
            let then: Opened = Box::new(move |this, opened, _, _| {
                this.session_classic_opening.remove(&id);
                if let Some(sid) = opened {
                    this.session_classics.insert(id, sid);
                }
            });
            this.open_session_then(launch, At::Tab(pane), Some(then), window, cx);
        });
    }

    /// The classic view at `reach`: an agent tab's own (it pauses, asking first when busy), or that terminal shown.
    fn classic_at(&mut self, reach: Reach, window: &mut Window, cx: &mut Context<Self>) {
        match reach {
            Reach::Agent(tab) => self.open_classic(tab, window, cx),
            Reach::Classic(_) => self.show_reach(reach, window, cx),
        }
    }

    /// Runs `f` on the Agents panel's sessions, outside this update (they read this workspace's open sessions).
    pub(crate) fn with_agent_sessions(
        &self,
        cx: &mut Context<Self>,
        f: impl FnOnce(
            &mut crate::agent_sessions::SessionsGroup,
            &mut Context<crate::agent_sessions::SessionsGroup>,
        ) + 'static,
    ) {
        if let Some(group) = self.right_sidebar.agents.clone() {
            cx.defer(move |cx| group.update(cx, f));
        }
    }

    /// The Agents panel's problem line says `text` (outside this update).
    fn tell_sessions(&self, text: String, cx: &mut Context<Self>) {
        if let Some(group) = self.right_sidebar.agents.clone() {
            cx.defer(move |cx| group.update(cx, |g, cx| g.set_problem(text, cx)));
        }
    }
}

#[cfg(test)]
#[path = "workspace_sessions_tests.rs"]
mod tests;
