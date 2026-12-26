//! Other agent tabs named in this tab's box (M11bf): the `@tab:` list, a pick as a pill that means its tab whatever it is
//! called by then, and what the agent is told of each tab a message names. Must not: call a tab (the agent's tools do).

use std::collections::HashMap;

use fuxx_workspace::model::TabId;
use gpui::{App, Context, Subscription};

use super::{AgentTab, Attachment};
use crate::agent_box::AtRow;
use crate::tab_calls::open_tabs::{OpenTabs, TabLine, matching};

/// What follows the `@` of a query for tabs.
const TABS: &str = "tab:";

/// What an `@` query looks for among the tabs, when it is for them.
pub(crate) fn tab_query(query: &str) -> Option<&str> {
    query.strip_prefix(TABS)
}

/// The pill of the tab called `handle`.
fn pill_of(handle: &str) -> String {
    format!("@{TABS}{handle}")
}

/// The box draws again when an open tab changes, while its list is open.
pub(super) fn follow(cx: &mut Context<AgentTab>) -> Subscription {
    cx.observe_global::<OpenTabs>(|_, cx| cx.notify())
}

/// The tabs `text` names by one of `pills`, each once, while it is open and still called that.
fn named_in(text: &str, pills: &HashMap<String, TabId>, tabs: &[TabLine]) -> Vec<Attachment> {
    let words: Vec<String> = pills.keys().cloned().collect();
    super::pills::pills_in(text, &words)
        .into_iter()
        .filter_map(|pill| {
            let line = tabs.iter().find(|l| pills.get(&pill) == Some(&l.tab))?;
            (pill_of(&line.handle) == pill).then(|| Attachment::Tab {
                tab: line.tab,
                handle: line.handle.clone(),
                agent: line.agent.to_string(),
                folder: line.folder.clone(),
            })
        })
        .collect()
}

impl AgentTab {
    /// The `@tab:` list's rows for `query`: none for an agent that can't reach another tab.
    pub(super) fn tab_rows(&self, query: &str, cx: &App) -> Vec<AtRow> {
        match self.own_tab() {
            Some(own) if self.reaches_tabs() => matching(OpenTabs::of(cx), own, query)
                .into_iter()
                .map(|(ix, positions)| AtRow::Tab { ix, positions })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Why the `@tab:` list has no row for `query`, when it has none.
    pub(crate) fn tab_note(&self, query: &str, cx: &App) -> Option<&'static str> {
        if !self.reaches_tabs() {
            return Some("This agent can't reach other tabs");
        }
        let none = |query| self.tab_rows(query, cx).is_empty();
        match (none(query), none("")) {
            (false, _) => None,
            (true, true) => Some("No other agent tab is open"),
            (true, false) => Some("No tab matches"),
        }
    }

    /// The tab at `ix` of the open ones picked: its pill in place of the query.
    pub(super) fn pick_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(line) = OpenTabs::of(cx).get(ix) else {
            return;
        };
        let (pill, tab) = (pill_of(&line.handle), line.tab);
        let typed = format!("{pill} ");
        self.tab_pills.insert(pill, tab);
        self.sync_box_atoms(cx);
        self.put_at(&typed, cx);
        self.at = None;
    }

    /// The "Tabs" row picked: the list goes on with the tabs.
    pub(super) fn list_tabs(&mut self, cx: &mut Context<Self>) {
        self.put_at(&pill_of(""), cx);
    }

    /// `typed` in place of the open list's `@query`.
    fn put_at(&mut self, typed: &str, cx: &mut Context<Self>) {
        if let Some(at) = &self.at {
            let range = at.at..at.at + 1 + at.query.len();
            self.composer
                .update(cx, |c, cx| c.replace(range, typed, cx));
            cx.notify();
        }
    }

    /// Tab `tab` is called `now` (none: it closed, and its pill is just text again).
    pub(crate) fn tab_renamed(&mut self, tab: TabId, now: Option<&str>, cx: &mut Context<Self>) {
        let held = self.tab_pills.iter().find(|(_, t)| **t == tab);
        let Some(old) = held.map(|(pill, _)| pill.clone()) else {
            return;
        };
        let new = now.map(pill_of);
        if new.as_ref() == Some(&old) {
            return;
        }
        self.tab_pills.remove(&old);
        if let Some(new) = new {
            self.composer
                .update(cx, |c, cx| c.reword_atom(&old, &new, cx));
            self.tab_pills.insert(new, tab);
        }
        self.sync_box_atoms(cx);
    }

    /// At send: the tabs `text` names, the box's pills forgotten.
    pub(super) fn take_named_tabs(&mut self, text: &str, cx: &App) -> Vec<Attachment> {
        named_in(text, &std::mem::take(&mut self.tab_pills), OpenTabs::of(cx))
    }

    /// A message comes back into the box: the tabs it names are pills again; the rest of what it had.
    pub(super) fn take_back_tabs(&mut self, had: Vec<Attachment>) -> Vec<Attachment> {
        let (tabs, rest) = (had.into_iter()).partition(|a| matches!(a, Attachment::Tab { .. }));
        for named in tabs {
            if let Attachment::Tab { tab, handle, .. } = named {
                self.tab_pills.insert(pill_of(&handle), tab);
            }
        }
        rest
    }
}

#[cfg(test)]
#[path = "tab_pills_tests.rs"]
mod tests;
