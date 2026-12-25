//! Where a clicked link opens (batch 3, chore 6): "Open links in" (Preferences → Browser) picks a
//! browser split on the right (the default), a new tab in the pane you clicked in, or your
//! default browser. `link_place` is the pure choice; `Workspace::open_link` acts on it. Your
//! focus stays where you clicked; a pane reused shows its new or found tab, whose pill flashes
//! once.
//!
//! A program's own browser opening (an auto-open, through the `auto_open` shims and
//! `fuxx link open URL`: `Workspace::link_open`) goes the same way from the terminal or agent
//! tab it runs in, even in a workspace you aren't looking at; its tab's pill always flashes,
//! and your focus stays where it is.

use serde_json::{Value, json};

use crate::appearance::OpenLinksIn;
use crate::layout_model::{Model, PaneId, TabId, TabKind, WorkspaceId};
use crate::split_tree::Dir;
use crate::workspace_api::{opt_str, required_str};
use fuxx_wire::scripting::{ApiError, Target, parse_target};

/// Below this width (points) the pane you clicked in isn't split: the link opens as a tab in it.
pub const SPLIT_BELOW: f32 = 560.0;

/// Where a link goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkPlace {
    /// The OS opens it: your default browser, or Mail for `mailto:`.
    Os,
    /// That URL is already open in the target pane: its tab is shown.
    Select(TabId),
    /// A new browser tab at the end of this pane's bar.
    TabIn(PaneId),
    /// A new browser pane split right of this one.
    Split(PaneId),
}

/// Where a link to open came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkFrom {
    /// Clicked (or the menu's Open Link): its tab's pill flashes when a pane is reused.
    Click,
    /// A program opened it by itself (`fuxx link open`): its tab's pill always flashes, since
    /// you didn't ask for it just now.
    AutoOpen,
}

/// The focus before a link opens from workspace `ws`: the focused tab, and `ws`'s own (its
/// focused pane's shown tab), for `keep_focus`.
pub fn focus_before(model: &Model, ws: WorkspaceId) -> (Option<TabId>, Option<TabId>) {
    let ws_tab = model
        .workspace(ws)
        .and_then(|w| model.pane(w.focused))
        .map(|p| p.active);
    (model.focused_tab(), ws_tab)
}

/// After a link opened from pane `from` of workspace `ws` into pane `pane`: the focus as it was
/// (`focus_before`). Into another pane, `ws`'s own focus and then yours go back; into `from`
/// itself (a new tab in this pane), the tab stays shown there, and your focus goes back only
/// when it was in another workspace (an auto-open from one you aren't looking at).
pub fn keep_focus(
    model: &mut Model,
    ws: WorkspaceId,
    from: PaneId,
    pane: PaneId,
    before: Option<TabId>,
    ws_before: Option<TabId>,
) {
    let elsewhere = before
        .and_then(|t| model.locate(t))
        .is_some_and(|(w, _)| w != ws);
    if pane != from
        && let Some(t) = ws_before
    {
        model.select_tab(t);
    }
    if (pane != from || elsewhere)
        && let Some(t) = before
    {
        model.select_tab(t);
    }
}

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

/// Whether a link from `origin` may open `url`: one of the schemes a link may have
/// (`links::allowed`), or (chore 35) a local page a program opened by itself (`open page.html`).
/// Output a terminal shows never opens a `file://`.
pub fn may_open(url: &str, origin: LinkFrom) -> bool {
    fuxx_term::links::allowed(url)
        || (origin == LinkFrom::AutoOpen && crate::browser_url::is_local_page(url))
}

/// Whether two addresses are the same page (a trailing `/` aside).
pub fn same_url(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

/// Where `url`, clicked in pane `from` of workspace `ws`, opens under `mode`.
///
/// - `mailto:` (anything not http or https or a local page, chore 35) and "Your default
///   browser": the OS.
/// - "A new tab in this pane": `from`.
/// - "A browser split on the right": the workspace's last link pane (`last`) while it is
///   still open, else its most recently used browser pane that isn't `from` (`used`: higher is
///   more recent; a tie goes to the right neighbour, else the first in reading order), else a
///   new split right of `from`, or, when `from` is too narrow to split (`from_narrow`), `from`.
///
/// In a pane, a tab already showing that URL is shown instead of a new one.
#[allow(clippy::too_many_arguments)]
pub fn link_place(
    model: &Model,
    ws: WorkspaceId,
    from: PaneId,
    url: &str,
    mode: OpenLinksIn,
    last: Option<PaneId>,
    from_narrow: bool,
    used: impl Fn(TabId) -> u64,
) -> LinkPlace {
    let lower = url.to_ascii_lowercase();
    let web = lower.starts_with("http://") || lower.starts_with("https://");
    // A local page (chore 35) goes where a web link would.
    let web = web || crate::browser_url::is_local_page(url);
    if !web || mode == OpenLinksIn::Browser {
        return LinkPlace::Os;
    }
    let browsers_in = |pane: PaneId| -> Vec<(TabId, Option<&str>)> {
        model
            .pane(pane)
            .map(|p| {
                p.tabs
                    .iter()
                    .filter_map(|t| match &t.kind {
                        TabKind::Browser { url } => Some((t.id, url.as_deref())),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let in_pane = |pane: PaneId| {
        browsers_in(pane)
            .into_iter()
            .find(|(_, u)| u.is_some_and(|u| same_url(u, url)))
            .map_or(LinkPlace::TabIn(pane), |(tab, _)| LinkPlace::Select(tab))
    };
    if mode == OpenLinksIn::ThisPane {
        return in_pane(from);
    }
    let Some(workspace) = model.workspace(ws) else {
        return LinkPlace::Split(from);
    };
    let open = |pane: PaneId| workspace.layout.contains(pane);
    let target = last.filter(|&p| open(p)).or_else(|| {
        let right = workspace
            .layout
            .neighbor(from, Dir::Right)
            .filter(|&p| !browsers_in(p).is_empty());
        let mut best: Option<(PaneId, u64)> = None;
        for pane in workspace.layout.leaves() {
            if pane == from {
                continue;
            }
            for (tab, _) in browsers_in(pane) {
                let u = used(tab);
                if best.is_none_or(|(_, b)| u > b) {
                    best = Some((pane, u));
                }
            }
        }
        // None used yet: the right neighbour's browser first.
        match best {
            Some((_, 0)) if right.is_some() => right,
            other => other.map(|(p, _)| p),
        }
    });
    match target {
        Some(pane) => in_pane(pane),
        None if from_narrow => in_pane(from),
        None => LinkPlace::Split(from),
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
    /// page's (`auto_open::takes`, chore 35), as a link clicked in the terminal or agent tab the
    /// request names (`caller_tab`). Answered at once: a page that loads, or doesn't, is the
    /// browser tab's business.
    pub(crate) fn link_open(
        &mut self,
        p: &Value,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> Result<Value, ApiError> {
        let url = required_str(p, "url")?;
        if !crate::auto_open::takes(url) {
            return Err(ApiError::bad_request(format!(
                "link open takes an http or https address or a local .html page, not {url}"
            )));
        }
        let agents = |n: u64| {
            self.agents
                .iter()
                .find(|(_, slot)| slot.id == n)
                .map(|(&tab, _)| tab)
        };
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
        let mode = cx.global::<crate::appearance::Appearance>().open_links_in;
        let Some((ws, from_pane)) = self.model.locate(from) else {
            self.open_url_outside(url, cx);
            return;
        };
        let narrow = self.pane_width(from_pane).is_some_and(|w| w < SPLIT_BELOW);
        let last = self.link_panes.get(&ws).copied();
        let place = link_place(&self.model, ws, from_pane, url, mode, last, narrow, |t| {
            self.browser_used(t, cx)
        });
        let (before, ws_before) = focus_before(&self.model, ws);
        let kind = || TabKind::Browser {
            url: Some(url.to_string()),
        };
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
            LinkPlace::TabIn(pane) => {
                let Some(opened) = self.model.add_tab(pane, kind()) else {
                    return;
                };
                (opened.tab, pane, pane != from_pane)
            }
            LinkPlace::Split(pane) => {
                let Some(opened) = self.model.split(pane, crate::split_tree::Axis::Row, kind())
                else {
                    return;
                };
                (opened.tab, opened.pane, false)
            }
        };
        // Your focus stays where you clicked (unless the link went into that same pane).
        keep_focus(&mut self.model, ws, from_pane, pane, before, ws_before);
        self.sync();
        if !self.browser_tabs.contains_key(&tab) {
            let view = self.make_browser_tab(tab, None, window, cx);
            view.update(cx, |view, cx| view.load(url, false, cx));
        }
        self.use_browser_tab(tab, cx);
        self.link_panes.insert(ws, pane);
        let still =
            cx.reduce_motion() || !fuxx_ui::platform::reduce_motion::Motion::get(cx).animations;
        if (reused || origin == LinkFrom::AutoOpen) && !still {
            self.flash_seq += 1;
            self.link_flash = Some((tab, self.flash_seq, std::time::Instant::now()));
        }
        self.save();
        self.activate(window, cx);
        cx.notify();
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
        let (tab, seq, at) = self.link_flash?;
        (at.elapsed() < std::time::Duration::from_millis(FLASH_MS)).then_some((tab, seq))
    }
}

/// How long a reused pane's tab pill flashes (as the latest prompt's jump: `agent_chat`).
pub const FLASH_MS: u64 = crate::agent_chat::FLASH_MS;

#[cfg(test)]
#[path = "link_route_tests.rs"]
mod tests;
