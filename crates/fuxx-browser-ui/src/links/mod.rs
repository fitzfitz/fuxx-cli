//! Where a clicked link opens (batch 3, chore 6): "Open links in" (Preferences → Browser) picks a browser split on the
//! right (the default), a new tab in the pane you clicked in, or your default browser. `link_place` is the choice,
//! `keep_focus` puts your focus back after it, `opens` keeps where each workspace's last link went. The app's
//! `browser_host` acts on them. Must not: open a link.

use fuxx_workspace::model::split_tree::Dir;
use fuxx_workspace::model::{Model, PaneId, TabId, WorkspaceId};

use fuxx_browser::address::same_local_page;

use crate::settings::OpenLinksIn;
use crate::tab::browser_of;

mod opens;

pub use opens::LinkOpens;

/// Below this width (points) the pane you clicked in isn't split: the link opens as a tab in it.
pub const SPLIT_BELOW: f32 = 560.0;

/// Where a link goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkPlace {
    /// The OS opens it: your default browser, or Mail for `mailto:`.
    Os,
    /// That URL is already open in the target pane: its tab is shown.
    Select(TabId),
    /// That page on disk is already open in the workspace: its tab is shown and loads it again.
    Refresh(TabId),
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
    if pane != from {
        put_focus_back(model, before, ws_before);
    } else if elsewhere {
        put_focus_back(model, before, None);
    }
}

/// The focus as `focus_before` had it, whatever was selected since.
pub fn put_focus_back(model: &mut Model, before: Option<TabId>, ws_before: Option<TabId>) {
    for tab in [ws_before, before].into_iter().flatten() {
        model.select_tab(tab);
    }
}

/// Whether a link from `origin` may open `url`: one of the schemes a link may have
/// (`links::allowed`), or (chore 35) a local page a program opened by itself (`open page.html`).
/// Output a terminal shows never opens a `file://`.
pub fn may_open(url: &str, origin: LinkFrom) -> bool {
    fuxx_term::links::allowed(url)
        || (origin == LinkFrom::AutoOpen && fuxx_browser::address::is_local_page(url))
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
/// In a pane, a tab already showing that URL is shown instead of a new one. A page on disk already open anywhere in `ws`
/// is loaded again in its tab (2026-12-30): of several, the one in the pane links go to, else the last used.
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
    let local = fuxx_browser::address::is_local_page(url);
    let web = web || local;
    if !web || mode == OpenLinksIn::Browser {
        return LinkPlace::Os;
    }
    let browsers_in = |pane: PaneId| -> Vec<(TabId, Option<&str>)> {
        model
            .pane(pane)
            .map(|p| {
                p.tabs
                    .iter()
                    .filter_map(|t| Some((t.id, browser_of(t.data.as_ref())?.url.as_deref())))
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
    if local {
        let first = if mode == OpenLinksIn::ThisPane {
            Some(from)
        } else {
            last
        };
        let shows = |tab: &TabId| {
            model
                .tab(*tab)
                .and_then(|t| browser_of(t.data.as_ref())?.url.as_deref())
                .is_some_and(|u| same_local_page(u, url))
        };
        let rank = |tab: &TabId| {
            let pane = model.locate(*tab).map(|(_, pane)| pane);
            (pane.is_some() && pane == first, used(*tab))
        };
        if let Some(tab) = model.tabs_of(ws).into_iter().filter(shows).max_by_key(rank) {
            return LinkPlace::Refresh(tab);
        }
    }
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

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
