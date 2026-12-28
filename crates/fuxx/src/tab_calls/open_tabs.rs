//! The open agent tabs as the `@tab:` list shows them: one window-wide list, in the sidebar's order, written only when
//! something in it changed. Must not: be read to decide where a call goes (`TabCalls` is).

use fuxx_term::status::Status;
use fuxx_text::fuzzy::{Needle, fuzzy};
use fuxx_workspace::model::TabId;
use gpui::{App, Context, Global, SharedString};

use crate::agent_tab::tab_item::{AgentData, agent_tabs};
use crate::workspace::Workspace;

/// An open agent tab.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TabLine {
    pub tab: TabId,
    pub handle: String,
    pub agent: SharedString,
    /// None before its first message.
    pub title: Option<String>,
    /// From home (`~/code/web`).
    pub folder: String,
    pub status: Status,
}

#[derive(Default)]
pub(crate) struct OpenTabs(Vec<TabLine>);

impl Global for OpenTabs {}

impl OpenTabs {
    pub(crate) fn of(cx: &App) -> &[TabLine] {
        cx.try_global::<Self>().map_or(&[], |open| &open.0)
    }
}

/// The tabs `query` finds, `own` left out: by handle first (best first, with the letters it matched), then by agent,
/// title or folder. An empty query finds them all, as they stand.
pub(crate) fn matching(lines: &[TabLine], own: TabId, query: &str) -> Vec<(usize, Vec<usize>)> {
    let others = || lines.iter().enumerate().filter(|(_, l)| l.tab != own);
    let mut by_handle: Vec<_> = others()
        .filter_map(|(ix, l)| fuzzy(query, &l.handle).map(|m| (m.score, ix, m.positions)))
        .collect();
    by_handle.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    let mut found: Vec<(usize, Vec<usize>)> = by_handle
        .into_iter()
        .map(|(_, ix, positions)| (ix, positions))
        .collect();
    let needle = Needle::new(query);
    let has = |text: &str| needle.in_text(text);
    for (ix, l) in others() {
        let elsewhere = has(&l.agent) || l.title.as_deref().is_some_and(has) || has(&l.folder);
        if elsewhere && !found.iter().any(|(seen, _)| *seen == ix) {
            found.push((ix, Vec::new()));
        }
    }
    found
}

impl Workspace {
    /// Every agent tab, in the sidebar's order.
    pub(super) fn open_tabs(&self) -> Vec<TabLine> {
        let home = self.places.home.as_deref();
        let spaces = self.model.display_order().into_iter();
        spaces
            .flat_map(|w| agent_tabs(&self.model, w))
            .filter_map(|tab| {
                let (slot, data) = (
                    self.agents.slot(tab)?,
                    self.model.data_of::<AgentData>(tab)?,
                );
                Some(TabLine {
                    tab,
                    handle: self.calls.names.of(tab)?.to_string(),
                    agent: slot.label.clone(),
                    title: data.title.clone(),
                    folder: fuxx_base::paths::home_relative(&data.cwd, home),
                    status: slot.shown_status(),
                })
            })
            .collect()
    }

    /// Tell every box which tabs are open now, and the browser tabs which a comment can go to, if that changed.
    pub(super) fn tell_open_tabs(&self, cx: &mut Context<Self>) {
        let now = self.open_tabs();
        if OpenTabs::of(cx) != now {
            cx.set_global(OpenTabs(now));
            self.tell_ask_targets(cx);
        }
    }
}

#[cfg(test)]
#[path = "open_tabs_tests.rs"]
mod tests;
