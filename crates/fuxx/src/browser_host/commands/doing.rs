//! What an agent does besides its steps on a page, told to the browser tabs: it has its answer, went to another page, is at
//! work, asks, is done. Must not: say what a page does then (`fuxx_browser::drive::Driver` does).

use std::time::Instant;

use fuxx_browser::drive::{Doing, Driver};
use fuxx_term::status::Status;
use fuxx_terminal_ui::layout::TerminalLayout;
use fuxx_workspace::model::TabId;
use gpui::Context;

use super::Caller;
use crate::workspace::Workspace;

impl Workspace {
    /// `caller` has its answer, and takes it in now.
    pub(super) fn agent_answered(&self, caller: Caller, cx: &mut Context<Self>) {
        if let Some(tab) = caller.tab(&self.model) {
            self.tell_drivers(None, |d| d.answered(tab.0, Instant::now()), cx);
        }
    }

    /// The agent in `tab` uses browser tab `on` now, and no other.
    pub(super) fn agent_goes_to(&self, tab: TabId, on: TabId, cx: &mut Context<Self>) {
        self.tell_drivers(Some(on), |d| d.leaves(tab.0), cx);
    }

    /// The agent in `tab` turned `status`: a page it uses is kept for it by that, whatever it works on.
    pub(crate) fn browser_agent_is(&self, tab: TabId, status: Status, cx: &mut Context<Self>) {
        let doing = match status {
            Status::Working => Doing::Works,
            Status::Waiting => Doing::Asks,
            Status::Done | Status::Idle => Doing::Done,
        };
        self.tell_drivers(None, |d| d.does(tab.0, doing), cx);
    }

    /// The same of terminal `session`.
    pub(crate) fn browser_terminal_is(&self, session: u64, status: Status, cx: &mut Context<Self>) {
        if let Some(tab) = self.model.terminal_tab(session) {
            self.browser_agent_is(tab, status, cx);
        }
    }

    /// `f` of who uses each page but that of browser tab `but`.
    fn tell_drivers(&self, but: Option<TabId>, f: impl Fn(&mut Driver), cx: &mut Context<Self>) {
        let views = self.browser_views().filter(|(t, _)| Some(*t) != but);
        let views: Vec<_> = views.map(|(_, v)| v.clone()).collect();
        for view in views {
            view.update(cx, |view, cx| view.driver(&f, cx));
        }
    }
}
