//! The agent tabs' side of Flying fuxx: how the core reads a remote tab (`Look`, from every window's Workspace),
//! running what it asks of one (a message, an answer, a pick, landing), and clearing every ✈ when remote stops for
//! all of them.

use super::host;
use crate::agent_tab::AgentTab;
use crate::workspace::Workspace;
use fuxx_base::ids::TabId;
use fuxx_remote::{TabView, ToTab};
use gpui::{App, Entity, WindowHandle};
use std::collections::HashMap;

const ALREADY: &str = "That was already answered at the Mac.";
const LANDED: &str = "✈ Remote off (from Telegram).";

/// The remote tabs as the phone sees them now.
pub(super) struct Look {
    views: HashMap<TabId, TabView>,
}

impl Look {
    pub(super) fn new(cx: &App, tabs: &[TabId]) -> Look {
        let mut views = HashMap::new();
        for handle in workspaces(cx) {
            let Ok(ws) = handle.read(cx) else { continue };
            views.extend(
                tabs.iter()
                    .filter_map(|tab| Some((*tab, ws.flying_view(*tab, cx)?))),
            );
        }
        Look { views }
    }
}

impl fuxx_remote::Look for Look {
    fn view(&self, tab: TabId) -> Option<TabView> {
        self.views.get(&tab).cloned()
    }
}

fn workspaces(cx: &App) -> Vec<WindowHandle<Workspace>> {
    cx.windows()
        .into_iter()
        .filter_map(|w| w.downcast::<Workspace>())
        .collect()
}

/// The window and agent tab of `tab`.
fn find(tab: TabId, cx: &App) -> Option<(WindowHandle<Workspace>, Entity<AgentTab>)> {
    workspaces(cx).into_iter().find_map(|handle| {
        let view = handle.read(cx).ok()?.agents.get(&tab)?.view.clone();
        Some((handle, view))
    })
}

/// Runs what the core asks of the tabs.
pub(super) fn run(to_tab: Vec<ToTab>, cx: &mut App) {
    for job in to_tab {
        match job {
            ToTab::Send { tab, text } => {
                if let Some((_, view)) = find(tab, cx) {
                    view.update(cx, |t, cx| t.send_from_phone(text, cx));
                }
            }
            ToTab::Answer { tab, id, answer } => {
                let done = find(tab, cx)
                    .map(|(_, v)| v.update(cx, |t, cx| t.answer_from_phone(&id, answer, cx)));
                if matches!(done, Some(Err(_))) {
                    tell(tab, ALREADY, cx);
                }
            }
            ToTab::AnswerQuestion { tab, id, answers } => {
                let done = find(tab, cx).map(|(_, v)| {
                    v.update(cx, |t, cx| t.answer_question_from_phone(&id, answers, cx))
                });
                if matches!(done, Some(Err(_))) {
                    tell(tab, ALREADY, cx);
                }
            }
            ToTab::Choose { tab, pick } => {
                if let Some((_, view)) = find(tab, cx) {
                    let line = view.update(cx, |t, cx| t.choose_from_phone(pick, cx));
                    tell(tab, &line, cx);
                }
            }
            ToTab::Run { tab, run } => {
                if let Some((_, view)) = find(tab, cx) {
                    let line = view.update(cx, |t, cx| t.run_from_phone(run, cx));
                    tell(tab, &line, cx);
                }
            }
            ToTab::Land { tab } => land_one(tab, LANDED, cx),
        }
    }
}

/// A plain reply in `tab`'s topic.
fn tell(tab: TabId, text: &str, cx: &mut App) {
    host::with_remote(cx, |remote, _| (remote.told(tab, text.to_string()), ()));
}

/// Remote went off for `tab` (landed from the phone, its topic not made): its ✈ goes, and the tab says `why`.
pub(super) fn land_one(tab: TabId, why: &'static str, cx: &mut App) {
    if let Some((handle, view)) = find(tab, cx) {
        let _ = handle.update(cx, |ws, _, cx| {
            ws.flying.remove(&tab);
            cx.notify();
        });
        view.update(cx, |t, cx| t.notice(why.into(), cx));
    }
}

/// Remote stopped for every tab: each tab's ✈ goes. Deferred: Settings' buttons run inside the window's own update,
/// where the window can't be updated again.
pub(super) fn land_all(cx: &mut App) {
    cx.defer(|cx| {
        for handle in workspaces(cx) {
            let _ = handle.update(cx, |ws, _, cx| {
                ws.flying.clear();
                cx.notify();
            });
        }
    });
}
