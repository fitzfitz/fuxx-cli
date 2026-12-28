//! The browser tab on the tab registry (Arch 3b): how its view is made, what the chrome shows for it (its page's title, a
//! globe), where an agent's goes, and an agent's closing of it. Its data is the crate's (`fuxx_browser_ui::tab`).
//! Must not: drive the page; the view and `pages` do.

use fuxx_workspace::tab::{Kind, TabData, TabHandle, TabItem, TabRegistry, load_as};
use gpui::{Context, Focusable, Window};

use crate::tab_bar::TabIcon;
use crate::tab_facts::TabFacts;
use crate::workspace::Workspace;
use fuxx_browser_ui::state::{BrowserPlace, browser_place};
use fuxx_browser_ui::tab::{BROWSER_TITLE, BrowserData, BrowserTab, browser_of};
use fuxx_terminal_ui::layout::TerminalLayout;
use fuxx_workspace::model::{Model, TabId};

pub(crate) fn register(registry: &mut TabRegistry<Workspace>) {
    registry.register(Kind::new(
        BrowserTab::KIND,
        load_as::<BrowserData>,
        make_view,
        facts,
    ));
}

fn make_view(
    workspace: &mut Workspace,
    tab: TabId,
    data: &dyn TabData,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Box<dyn TabHandle> {
    let url = browser_of(data).and_then(|b| b.url.clone());
    Box::new(workspace.make_browser_tab(tab, url, window, cx))
}

fn facts(workspace: &Workspace, tab: TabId, _: &dyn TabData) -> TabFacts {
    browser_facts(workspace.browsers.title(tab))
}

/// What the chrome shows for a browser tab whose page last told `title` (`BrowserTabs::titles`; none: "New tab"): that, a
/// globe, no mark.
pub(crate) fn browser_facts(title: Option<&str>) -> TabFacts {
    TabFacts {
        pops_out: true,
        ..TabFacts::idle(
            title.unwrap_or(BROWSER_TITLE).to_string().into(),
            TabIcon::Globe,
            crate::palette_items::Focused::Browser,
        )
    }
}

/// Where an agent's browser goes: `browser_place` in the workspace and pane of its terminal
/// `sN`; none when no tab shows it.
pub(super) fn agent_place(
    model: &Model,
    terminal: u64,
    used: impl Fn(TabId) -> u64,
) -> Option<BrowserPlace> {
    let (ws, pane) = model.locate(model.terminal_tab(terminal)?)?;
    Some(browser_place(model, ws, pane, used))
}

impl Workspace {
    /// Close browser tab `tab` for an agent (`browser.close`): its page leaves the window at once,
    /// and the person's focus, menus and boxes stay as they are, unless the keyboard was in the
    /// tab that went: then the pane's next tab takes it. (The person's closes go through
    /// `close_item_tab`.)
    pub(crate) fn close_browser_tab(
        &mut self,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_keyboard = self
            .browser_tab(tab)
            .is_some_and(|v| v.read(cx).focus_handle(cx).contains_focused(window, cx));
        if self.model.close_tab(tab).is_none() {
            return;
        }
        self.sync();
        self.close_browser_pages(cx);
        self.save();
        if self.all_gone() {
            let conns = self.scripting.subscribers().to_vec();
            self.quit_after_flush(conns, None, window, cx);
            return;
        }
        if had_keyboard {
            self.focus_active(window, cx);
        }
        self.note_focus();
        cx.notify();
    }
}

#[cfg(test)]
#[path = "tab_item_tests.rs"]
mod tests;
