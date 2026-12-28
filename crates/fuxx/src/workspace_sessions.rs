//! The workspace's reach to a recorded session (the Agents panel redesign, chore 2026-12-21; spec
//! `docs/superpowers/specs/2026-12-21-agents-panel-redesign-design.md`, goals 3 and 6): which tab shows it — an agent
//! tab, or a terminal opened as its classic view (`session_classics`) — in any window; Go to tab shows an agent tab
//! first (else resumes it); Open in Classic View shows the classic terminal there is first, else runs an agent tab's
//! own, else opens a terminal on the session's resume command once nothing else holds it (else says why not).

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::{App, Context, Window, WindowHandle, WindowId};

use crate::restore::{Launch, SavedSession};
use crate::workspace::{At, Opened, Workspace};
use crate::workspace_agent::{
    Classic, Holder, bad_id_notice, classic_command, conversation_holder, runs_conversation,
};
use fuxx_agent::presets::Preset;
use fuxx_agent::providers::{self, Provider};
use fuxx_term::procs::Proc;
use fuxx_workspace::model::TabId;

/// What the panel says when no classic view opened because of `holder` (`terminal`: fuxx's terminal running it).
pub(crate) fn classic_refused(label: &str, holder: &Holder, terminal: Option<&str>) -> String {
    if *holder == Holder::Unchecked {
        return format!("Couldn't check whether {label} already runs this session — try again.");
    }
    let place = terminal.unwrap_or("another terminal");
    format!("{label} already runs this session in {place} — quit it there to open a classic view.")
}

/// fuxx's terminal (of `shells`: each one's id and shell pid) whose shell runs session `id` of `provider` in `table`.
pub(crate) fn holding_terminal(
    table: &[Proc],
    provider: &dyn Provider,
    id: &str,
    shells: &[(u64, u32)],
) -> Option<u64> {
    let parent = |pid: u32| table.iter().find(|p| p.pid == pid).map(|p| p.ppid);
    table
        .iter()
        .filter(|p| runs_conversation(p, provider, id))
        .find_map(|p| {
            // Up its parents (as many steps as there are processes: never round a loop) to a shell of fuxx's.
            let mut pid = Some(p.pid);
            (0..table.len()).find_map(|_| {
                let at = pid?;
                let found = shells
                    .iter()
                    .find(|(_, shell)| *shell == at)
                    .map(|(sid, _)| *sid);
                pid = parent(at).filter(|&up| up > 1);
                found
            })
        })
}

/// What the panel says when the classic view's terminal didn't open.
pub(crate) const NOT_OPENED: &str = "Couldn't open a classic view — try again.";

/// What shows a session in a window: an agent tab, else a terminal opened as its classic view (`sN`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    Agent(TabId),
    Classic(u64),
}

/// What a window shows of the record: its agent tabs' sessions, its live classic terminals' (by session).
pub(crate) struct Shows {
    pub(crate) agent_tabs: Vec<(TabId, String)>,
    pub(crate) classics: HashMap<String, u64>,
}

/// A kind of tab that can show a session.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Agent,
    Classic,
}

/// Go to tab looks for an agent tab first; Open in Classic View, for the classic terminal there is.
pub(crate) const GO_TO: [Kind; 2] = [Kind::Agent, Kind::Classic];
pub(crate) const CLASSIC: [Kind; 2] = [Kind::Classic, Kind::Agent];

/// Where session `id` shows among `windows` (this one first): the first kind of `order` any window has, this
/// window's before another's; its window's index.
pub(crate) fn reach_in(windows: &[Shows], id: &str, order: [Kind; 2]) -> Option<(usize, Reach)> {
    order.into_iter().find_map(|kind| {
        windows.iter().enumerate().find_map(|(i, w)| {
            let reach = match kind {
                Kind::Agent => w
                    .agent_tabs
                    .iter()
                    .find(|(_, s)| s == id)
                    .map(|(t, _)| Reach::Agent(*t)),
                Kind::Classic => w.classics.get(id).copied().map(Reach::Classic),
            };
            reach.map(|r| (i, r))
        })
    })
}

/// Every window's workspace, but `skip`'s: inside its own update, a workspace can't be read here.
pub(crate) fn every_workspace(
    skip: Option<WindowId>,
    cx: &App,
) -> impl Iterator<Item = (WindowHandle<Workspace>, &Workspace)> {
    let windows = cx.windows().into_iter();
    windows
        .filter(move |w| Some(w.window_id()) != skip)
        .filter_map(|w| w.downcast::<Workspace>())
        .filter_map(|handle| Some((handle, handle.read(cx).ok()?)))
}

impl Workspace {
    /// What this window shows of the record (its classic terminals still there).
    fn shows(&self, cx: &App) -> Shows {
        let live = self.agents.session_classics();
        let live = live.filter(|(_, sid)| self.index_of(*sid).is_some());
        Shows {
            agent_tabs: self.agent_conversation_tabs(cx),
            classics: live.map(|(id, sid)| (id.clone(), sid)).collect(),
        }
    }

    /// Every session a tab of this window shows: its agent tabs', and its live classic terminals' from the panel.
    pub(crate) fn open_session_ids(&self, cx: &App) -> Vec<String> {
        let mut ids = self.agent_conversations(cx);
        ids.extend(
            self.agents
                .session_classics()
                .filter(|(_, sid)| self.index_of(*sid).is_some())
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

    /// The window that shows session `id` (by `order`: `reach_in`), brought forward unless it's this one; `then`
    /// runs there with its reach. None shows it: false.
    fn at_reach(
        &mut self,
        id: &str,
        order: [Kind; 2],
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Workspace, Reach, &mut Window, &mut Context<Workspace>) + 'static,
    ) -> bool {
        let own = window.window_handle().window_id();
        let (mut handles, mut windows) = (vec![None], vec![self.shows(cx)]);
        for (handle, ws) in every_workspace(Some(own), cx) {
            windows.push(ws.shows(cx));
            handles.push(Some(handle));
        }
        let Some((i, reach)) = reach_in(&windows, id, order) else {
            return false;
        };
        self.in_window(handles[i], window, cx, move |ws, window, cx| {
            then(ws, reach, window, cx)
        });
        true
    }

    /// Runs `then` in `other` window's workspace, brought forward; none: in this one.
    pub(crate) fn in_window(
        &mut self,
        other: Option<WindowHandle<Workspace>>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
    ) {
        let Some(handle) = other else {
            return then(self, window, cx);
        };
        cx.defer(move |cx| {
            let _ = handle.update(cx, |ws, window, cx| {
                window.activate_window();
                cx.activate(true);
                then(ws, window, cx);
            });
        });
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
        if self.at_reach(&id, GO_TO, window, cx, |ws, reach, window, cx| {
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
        if self.at_reach(&id, CLASSIC, window, cx, |ws, reach, window, cx| {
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
        let (name, label) = (provider.info().name.to_string(), provider.info().label);
        if !self.agents.start_session_classic(&id) {
            return;
        }
        self.with_ps(window, cx, move |this, table, window, cx| {
            let held = conversation_holder(table.as_deref(), provider, &id, &[], &Classic::Closed);
            let pane = this.model.focused_pane();
            let Some(pane) = pane.filter(|_| held == Holder::Free) else {
                this.agents.session_classic_started(&id);
                let words = match held {
                    Holder::Free => NOT_OPENED.to_string(),
                    _ => {
                        let shells = this.shell_pids(cx);
                        let table = table.as_deref().unwrap_or_default();
                        let terminal = holding_terminal(table, provider, &id, &shells)
                            .map(|sid| this.terminal_label(sid).to_string());
                        classic_refused(label, &held, terminal.as_deref())
                    }
                };
                this.tell_sessions(words, cx);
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
            let then: Opened = Box::new(move |this, opened, _, cx| {
                this.agents.session_classic_started(&id);
                match opened {
                    Some(sid) => this.agents.note_session_classic(id, sid),
                    None => this.tell_sessions(NOT_OPENED.into(), cx),
                }
            });
            this.open_session_then(launch, At::Tab(pane), Some(then), window, cx);
        });
    }

    /// Each local terminal's id and shell pid (a background service's have none here).
    fn shell_pids(&self, cx: &App) -> Vec<(u64, u32)> {
        let items = self.sessions.items().iter();
        items
            .filter_map(|s| Some((s.id, s.view.read(cx).working_folder().1?)))
            .collect()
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
        if let Some(group) = self.panels.agents.group.clone() {
            cx.defer(move |cx| group.update(cx, f));
        }
    }

    /// The Agents panel's problem line says `text` (outside this update).
    fn tell_sessions(&self, text: String, cx: &mut Context<Self>) {
        if let Some(group) = self.panels.agents.group.clone() {
            cx.defer(move |cx| group.update(cx, |g, cx| g.set_problem(text, cx)));
        }
    }
}

#[cfg(test)]
#[path = "workspace_sessions_tests.rs"]
mod tests;
