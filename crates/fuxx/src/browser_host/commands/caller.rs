//! Who a `browser.*` command comes from, and so where its browser is: the workspace its own tab is in.
//! Must not: open or close a tab.

use fuxx_browser_ui::state::{BrowserPlace, browser_place};
use fuxx_browser_ui::tab::is_browser;
use fuxx_terminal_ui::layout::TerminalLayout;
use fuxx_wire::scripting::ApiError;
use fuxx_workspace::model::{Model, PaneId, TabId, WorkspaceId};

/// The agent in a terminal (`sN`), or the one in an agent tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Caller {
    Terminal(u64),
    AgentTab(TabId),
}

impl Caller {
    pub(super) fn tab(self, model: &Model) -> Option<TabId> {
        match self {
            Self::Terminal(session) => model.terminal_tab(session),
            Self::AgentTab(tab) => Some(tab),
        }
    }

    /// Its workspace and pane; none when no tab shows it.
    pub(super) fn seat(self, model: &Model) -> Option<(WorkspaceId, PaneId)> {
        model.locate(self.tab(model)?)
    }

    /// Where its browser goes: `browser_place` in its workspace and pane.
    pub(super) fn place(self, model: &Model, used: impl Fn(TabId) -> u64) -> Option<BrowserPlace> {
        let (ws, pane) = self.seat(model)?;
        Some(browser_place(model, ws, pane, used))
    }

    /// The browser tabs of its workspace, in reading order.
    pub(in crate::browser_host) fn browser_tabs(self, model: &Model) -> Vec<TabId> {
        let tabs = self.seat(model).map(|(ws, _)| model.tabs_of(ws));
        (tabs.into_iter().flatten())
            .filter(|t| model.tab(*t).is_some_and(|t| is_browser(t.data.as_ref())))
            .collect()
    }

    /// What its files are named after.
    pub(super) fn name(self) -> String {
        match self {
            Self::Terminal(session) => format!("s{session}"),
            Self::AgentTab(tab) => format!("a{}", tab.0),
        }
    }

    /// The error every command but `open`, `tabs` and `new-tab` answers when its workspace has no browser tab.
    pub(in crate::browser_host) fn no_browser(self) -> ApiError {
        match self {
            Self::Terminal(session) => ApiError::not_found(format!(
                "no browser for s{session} (fuxx browser open URL first)"
            )),
            Self::AgentTab(_) => {
                ApiError::not_found("no browser is open here (open a page's url first)")
            }
        }
    }
}

#[cfg(test)]
#[path = "caller_tests.rs"]
mod tests;
