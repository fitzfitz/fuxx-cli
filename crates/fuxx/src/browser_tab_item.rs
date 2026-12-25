//! The browser tab on the tab registry (Arch 3b): its data in the layout (the address a restore reopens), how its view
//! is made, what the chrome shows for it (its page's title, a globe), and what closing it leaves (its view kept until
//! the workspace takes its page out of the window, `close_browser_pages`). Must not: drive the page; the view and
//! `workspace_browser` do.

use fuxx_workspace::tab::{
    Close, Kind, RenderPolicy, TabData, TabHandle, TabItem, TabRegistry, load_as,
};
use gpui::{Context, Focusable, Window};
use serde::{Deserialize, Serialize};

use crate::browser_tab::BrowserTab;
use crate::layout_model::{Model, TabId, TabKind};
use crate::tab_bar::{BROWSER_TITLE, TabIcon};
use crate::tab_facts::TabFacts;
use crate::workspace::Workspace;

/// A browser tab's data: the address to open (none: a blank page), saved only once it has one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

fuxx_workspace::serde_tab_data!(BrowserData, BrowserTab::KIND);

impl BrowserData {
    pub fn new(url: Option<String>) -> Self {
        Self { url }
    }

    /// The layout's kind for a browser tab opening this.
    pub fn kind(self) -> TabKind {
        TabKind::Item(Box::new(self))
    }
}

impl TabItem for BrowserTab {
    const KIND: &'static str = "browser";

    /// Drawn each frame: its page sits over it and follows where it's drawn.
    fn render_policy(&self) -> RenderPolicy {
        RenderPolicy::Live
    }

    /// Its page leaves the window only when the workspace says (`close_browser_pages`, which also wipes saved data
    /// that no open page needs).
    const CLOSE: Close = Close::KeepAlive;
}

/// The browser `kind` opens, if it's a browser tab's.
pub fn browser_of(kind: &TabKind) -> Option<&BrowserData> {
    kind.data::<BrowserData>()
}

/// Whether `kind` is a browser tab's.
pub fn is_browser(kind: &TabKind) -> bool {
    browser_of(kind).is_some()
}

/// Browser tab `tab`'s page is at `url` now: kept as the address it reopens (not a blank page). Whether that changed
/// it (false for an unknown tab or one not a browser's).
pub fn follow_page(model: &mut Model, tab: TabId, url: &str) -> bool {
    let now = Some(url).filter(|u| !u.is_empty() && *u != "about:blank");
    let Some(data) = model.data_of_mut::<BrowserData>(tab) else {
        return false;
    };
    if now.is_none() || data.url.as_deref() == now {
        return false;
    }
    data.url = now.map(str::to_string);
    true
}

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
    let url = fuxx_workspace::tab::data_as::<BrowserData>(data).and_then(|b| b.url.clone());
    Box::new(workspace.make_browser_tab(tab, url, window, cx))
}

fn facts(workspace: &Workspace, tab: TabId, _: &dyn TabData) -> TabFacts {
    browser_facts(workspace.browser_titles.get(&tab).map(String::as_str))
}

/// What the chrome shows for a browser tab whose page last told `title` (`browser_titles`; none: "New tab"): that, a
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
        if let Some(menu) = &self.pane_tab_menu
            && menu.tab == tab
        {
            self.pane_tab_menu = None;
        }
        self.sync();
        self.close_browser_pages(cx);
        self.save();
        if self.all_gone() {
            let conns = self.subscribers.clone();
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

/// A saved browser tab (the tests' shorthand and the transitional loader's).
#[cfg(test)]
pub fn saved(url: Option<String>) -> fuxx_workspace::tab::SavedTab {
    use fuxx_workspace::tab::SavedTab;
    SavedTab::from_data(
        &BrowserData::new(url),
        &mut fuxx_workspace::tab::SaveSink::default(),
    )
}

#[cfg(test)]
#[path = "browser_tab_item_tests.rs"]
mod tests;
