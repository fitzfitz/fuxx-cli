//! What an agent does between its steps on a page, told to the browser tabs: it has its answer, works elsewhere, writes,
//! asks. Must not: say what a page does then (`fuxx_browser::drive::Driver` does).

use std::time::Instant;

use fuxx_browser::drive::{Doing, Driver};
use fuxx_browser_ui::state::BrowserPlace;
use fuxx_term::status::Status;
use fuxx_terminal_ui::layout::TerminalLayout;
use fuxx_workspace::model::TabId;
use gpui::Context;

use super::Caller;
use crate::workspace::Workspace;

impl Workspace {
    /// `caller` has its answer, and takes it in now.
    pub(super) fn agent_answered(&self, caller: Caller, cx: &mut Context<Self>) {
        let place = caller.place(&self.model, |t| self.browser_used(t, cx));
        if let Some(BrowserPlace::Reuse(tab)) = place
            && let (Some(who), Some(view)) = (caller.tab(&self.model), self.browser_tab(tab))
        {
            let answered = |d: &mut Driver| d.answered(who.0, Instant::now());
            view.clone()
                .update(cx, |view, cx| view.driver(answered, cx));
        }
    }

    /// The agent in `tab` does something else than a step on a page.
    pub(crate) fn browser_agent_does(&mut self, tab: TabId, doing: Doing, cx: &mut Context<Self>) {
        self.agent_does_but_on(tab, doing, None, cx);
    }

    /// The same, but for browser tab `on`.
    pub(super) fn agent_does_but_on(
        &self,
        tab: TabId,
        doing: Doing,
        on: Option<TabId>,
        cx: &mut Context<Self>,
    ) {
        let views = self.browser_views().filter(|(t, _)| Some(*t) != on);
        let views: Vec<_> = views.map(|(_, v)| v.clone()).collect();
        for view in views {
            view.update(cx, |view, cx| {
                view.driver(|d| d.does(tab.0, doing, Instant::now()), cx)
            });
        }
    }

    /// Terminal `session` turned `status`: all that is told of what the agent in it does.
    pub(crate) fn browser_terminal_is(
        &mut self,
        session: u64,
        status: Status,
        cx: &mut Context<Self>,
    ) {
        let doing = match status {
            Status::Working => return,
            Status::Waiting => Doing::Asks,
            Status::Done | Status::Idle => Doing::Elsewhere,
        };
        if let Some(tab) = self.model.terminal_tab(session) {
            self.browser_agent_does(tab, doing, cx);
        }
    }
}
