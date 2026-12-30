//! Opening a link in the workspace: a clicked one (`open_link`), and a program's own (an auto-open, through the
//! `open_shims` shims and `fuxx link open URL`: `link_open`), which goes the same way from the terminal or agent tab it
//! runs in, even in a workspace you aren't looking at; its tab's pill always flashes. Your focus stays where it is.
//! Must not: choose the place; `fuxx_browser_ui::links` does.

use std::time::Instant;

use fuxx_browser_ui::links::{
    LinkFrom, LinkPlace, SPLIT_BELOW, focus_before, keep_focus, link_place, may_open,
    put_focus_back,
};
use fuxx_browser_ui::settings::BrowserSettings;
use fuxx_terminal_ui::layout::TerminalLayout;
use serde_json::{Value, json};

use fuxx_browser_ui::tab::{BrowserData, follow_page};
use fuxx_wire::params::{opt_str, required_str};
use fuxx_wire::scripting::{ApiError, Target, parse_target};
use fuxx_workspace::model::{Model, PaneId, TabId};

/// The tab a `link.open` request runs in: agent tab `agent` (`aN`; `agents` finds its tab by
/// number), else terminal `caller` (`sN`'s number). Neither, or a bad one, is an error.
pub fn caller_tab(
    model: &Model,
    agents: impl Fn(u64) -> Option<TabId>,
    p: &Value,
) -> Result<TabId, ApiError> {
    if let Some(agent) = opt_str(p, "agent")? {
        let Target::Agent(n) = parse_target(agent) else {
            return Err(ApiError::bad_request(format!(
                "agent must be an agent tab like a2, not {agent}"
            )));
        };
        return agents(n).ok_or_else(|| ApiError::not_found(format!("no agent tab a{n}")));
    }
    match p.get("caller").and_then(Value::as_u64) {
        Some(id) => model
            .terminal_tab(id)
            .ok_or_else(|| ApiError::not_found(format!("no session s{id}"))),
        None => Err(ApiError::bad_request(
            "link open runs in a fuxx terminal or agent tab (FUXX_SESSION or FUXX_AGENT_TAB)",
        )),
    }
}

impl crate::workspace::Workspace {
    /// A link clicked (or the menu's Open Link) in tab `from`: where `link_place` says.
    pub(crate) fn open_link(
        &mut self,
        from: TabId,
        url: &str,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) {
        self.open_link_from(from, url, LinkFrom::Click, window, cx);
    }

    /// `link.open` (`fuxx link open URL`, a shim's): `url`, an http or https address or a local
    /// page's (`open_shims::takes`, chore 35), as a link clicked in the terminal or agent tab the
    /// request names (`caller_tab`). Answered at once: a page that loads, or doesn't, is the
    /// browser tab's business.
    pub(crate) fn link_open(
        &mut self,
        p: &Value,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> Result<Value, ApiError> {
        let url = required_str(p, "url")?;
        if !fuxx_browser::open_shims::takes(url) {
            return Err(ApiError::bad_request(format!(
                "link open takes an http or https address or a local .html page, not {url}"
            )));
        }
        let agents = |n: u64| self.agents.tab_of(n);
        let from = caller_tab(&self.model, agents, p)?;
        self.open_link_from(from, url, LinkFrom::AutoOpen, window, cx);
        Ok(json!({}))
    }

    /// `open_link`, the link from `origin`.
    pub(crate) fn open_link_from(
        &mut self,
        from: TabId,
        url: &str,
        origin: LinkFrom,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) {
        // Only the schemes a link may have (`links::allowed`): never a script, and `file://`
        // only for a program's own opening of a local page (`may_open`, chore 35).
        if !may_open(url, origin) {
            return;
        }
        let mode = cx.global::<BrowserSettings>().open_links_in;
        let Some((ws, from_pane)) = self.model.locate(from) else {
            self.open_url_outside(url, cx);
            return;
        };
        let narrow = self.pane_width(from_pane).is_some_and(|w| w < SPLIT_BELOW);
        let last = self.links.pane_in(ws);
        let place = link_place(&self.model, ws, from_pane, url, mode, last, narrow, |t| {
            self.browser_used(t, cx)
        });
        let (before, ws_before) = focus_before(&self.model, ws);
        let kind = || BrowserData::default().boxed();
        let (tab, pane, reused) = match place {
            LinkPlace::Os => {
                self.open_url_outside(url, cx);
                return;
            }
            LinkPlace::Select(tab) => {
                let Some((_, pane)) = self.model.locate(tab) else {
                    return;
                };
                self.model.select_tab(tab);
                (tab, pane, true)
            }
            LinkPlace::Refresh(tab) => {
                self.refresh_page(tab, url, (before, ws_before), cx);
                return;
            }
            LinkPlace::TabIn(pane) => {
                let Some(opened) = self.model.add_tab(pane, kind()) else {
                    return;
                };
                (opened.tab, pane, pane != from_pane)
            }
            LinkPlace::Split(pane) => {
                let Some(opened) =
                    self.model
                        .split(pane, fuxx_workspace::model::split_tree::Axis::Row, kind())
                else {
                    return;
                };
                (opened.tab, opened.pane, false)
            }
        };
        // Your focus stays where you clicked (unless the link went into that same pane).
        keep_focus(&mut self.model, ws, from_pane, pane, before, ws_before);
        self.sync();
        if self.browser_tab(tab).is_none() {
            self.load_new_browser_tab(tab, url, false, window, cx);
        }
        self.use_browser_tab(tab, cx);
        self.links.opened(ws, pane);
        if reused || origin == LinkFrom::AutoOpen {
            self.flash_tab(tab, cx);
        }
        self.save();
        self.activate(window, cx);
        cx.notify();
    }

    /// The page on disk in browser tab `tab` is opened again, at `url`: shown, loaded anew, its pill flashing. Your focus
    /// is `before` again even in the tab's own pane, and links keep the pane they go to.
    fn refresh_page(
        &mut self,
        tab: TabId,
        url: &str,
        before: (Option<TabId>, Option<TabId>),
        cx: &mut gpui::Context<Self>,
    ) {
        self.model.select_tab(tab);
        put_focus_back(&mut self.model, before.0, before.1);
        self.sync();
        if let Some(view) = self.browser_tab(tab).cloned() {
            view.update(cx, |view, cx| view.show_again(url, cx));
        }
        follow_page(&mut self.model, tab, url);
        self.use_browser_tab(tab, cx);
        self.flash_tab(tab, cx);
        self.save();
        cx.notify();
    }

    /// `tab`'s pill flashes, unless motion is off.
    fn flash_tab(&mut self, tab: TabId, cx: &gpui::Context<Self>) {
        let moves = fuxx_ui::platform::reduce_motion::Motion::get(cx).animations;
        if moves && !cx.reduce_motion() {
            self.links.flash(tab, Instant::now());
        }
    }

    /// How wide pane `pane` was last drawn (points); none before the first frame or for a pane
    /// not on screen.
    pub(crate) fn pane_width(&self, pane: PaneId) -> Option<f32> {
        let area = self.pane_area_rect()?;
        self.shown_layout()?
            .rects(area)
            .into_iter()
            .find(|(id, _)| *id == pane)
            .map(|(_, r)| r.w)
    }

    /// The tab whose pill flashes now (a link opened into a pane already there), with its
    /// animation's number; none once the flash is over.
    pub(crate) fn flashing_tab(&self) -> Option<(TabId, u64)> {
        self.links.flashing(Instant::now())
    }
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
