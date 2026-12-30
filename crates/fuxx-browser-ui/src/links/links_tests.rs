use super::*;
use crate::tests_kit::Other;
use fuxx_workspace::model::split_tree::Axis;
use fuxx_workspace::tab::TabData;

const URL: &str = "https://example.com/docs";

fn browser(url: Option<&str>) -> Box<dyn TabData> {
    crate::tab::BrowserData::new(url.map(str::to_string)).boxed()
}

/// A workspace of one terminal pane.
fn one() -> (Model, WorkspaceId, PaneId) {
    let mut m = Model::new();
    let o = m.new_workspace(0, Other::boxed(1)).unwrap();
    (m, o.workspace, o.pane)
}

const NEVER: fn(TabId) -> u64 = |_| 0;

#[test]
fn same_url_ignores_a_trailing_slash() {
    assert!(same_url("https://a.dev/", "https://a.dev"));
    assert!(same_url("https://a.dev/x", "https://a.dev/x"));
    assert!(!same_url("https://a.dev/x", "https://a.dev/y"));
}

/// Chore 35: a local page a program opens (`open page.html`) goes where a web link would;
/// a clicked one never opens (`links::allowed` stays the boundary for output).
#[test]
fn only_a_program_s_own_opening_may_open_a_local_page() {
    let page = "file:///x/my-app/index.html";
    assert!(may_open(page, LinkFrom::AutoOpen));
    assert!(!may_open(page, LinkFrom::Click));
    assert!(!may_open("file:///etc/hosts", LinkFrom::AutoOpen));
    assert!(may_open(URL, LinkFrom::Click) && may_open(URL, LinkFrom::AutoOpen));
    let (m, ws, p) = one();
    let place = |url, mode| link_place(&m, ws, p, url, mode, None, false, NEVER);
    assert_eq!(place(page, OpenLinksIn::Split), LinkPlace::Split(p));
    assert_eq!(place(page, OpenLinksIn::ThisPane), LinkPlace::TabIn(p));
    assert_eq!(place(page, OpenLinksIn::Browser), LinkPlace::Os);
}

#[test]
fn mail_and_the_default_browser_go_to_the_os() {
    let (m, ws, p) = one();
    let place = |url, mode| link_place(&m, ws, p, url, mode, None, false, NEVER);
    assert_eq!(place("mailto:a@b.c", OpenLinksIn::Split), LinkPlace::Os);
    assert_eq!(place("MAILTO:a@b.c", OpenLinksIn::ThisPane), LinkPlace::Os);
    assert_eq!(place(URL, OpenLinksIn::Browser), LinkPlace::Os);
}

#[test]
fn the_first_link_splits_right_unless_the_pane_is_narrow() {
    let (m, ws, p) = one();
    assert_eq!(
        link_place(&m, ws, p, URL, OpenLinksIn::Split, None, false, NEVER),
        LinkPlace::Split(p)
    );
    assert_eq!(
        link_place(&m, ws, p, URL, OpenLinksIn::Split, None, true, NEVER),
        LinkPlace::TabIn(p)
    );
}

#[test]
fn the_next_link_is_a_tab_in_the_last_link_pane_and_the_same_url_selects() {
    let (mut m, ws, p) = one();
    let right = m.split(p, Axis::Row, browser(Some(URL))).unwrap();
    let place =
        |m: &Model, url, last| link_place(m, ws, p, url, OpenLinksIn::Split, last, false, NEVER);
    assert_eq!(
        place(&m, "https://other.dev", Some(right.pane)),
        LinkPlace::TabIn(right.pane)
    );
    assert_eq!(
        place(&m, "https://example.com/docs/", Some(right.pane)),
        LinkPlace::Select(right.tab)
    );
    // No last link pane known: the browser pane beside it all the same.
    assert_eq!(
        place(&m, "https://other.dev", None),
        LinkPlace::TabIn(right.pane)
    );
    // The last link pane closed (not in the workspace): found again by its browser.
    assert_eq!(
        place(&m, "https://other.dev", Some(PaneId(999))),
        LinkPlace::TabIn(right.pane)
    );
}

#[test]
fn the_most_recently_used_browser_pane_wins_but_never_the_source_pane() {
    let (mut m, ws, p) = one();
    let a = m.split(p, Axis::Row, browser(None)).unwrap();
    let b = m.split(a.pane, Axis::Column, browser(None)).unwrap();
    // A browser tab in the source pane itself doesn't count.
    let own = m.add_tab(p, browser(None)).unwrap();
    let used = |t: TabId| match t {
        t if t == b.tab => 7,
        t if t == own.tab => 9,
        _ => 1,
    };
    assert_eq!(
        link_place(&m, ws, p, URL, OpenLinksIn::Split, None, false, used),
        LinkPlace::TabIn(b.pane)
    );
    // A tie: the right neighbour holding a browser.
    assert_eq!(
        link_place(&m, ws, p, URL, OpenLinksIn::Split, None, false, NEVER),
        LinkPlace::TabIn(a.pane)
    );
}

/// Two workspaces: `a` (one terminal, focused) and `b` (one terminal), as (model, a's tab,
/// b's workspace, b's pane, b's tab).
fn two() -> (Model, TabId, WorkspaceId, PaneId, TabId) {
    let mut m = Model::new();
    let b = m.new_workspace(0, Other::boxed(2)).unwrap();
    let a = m.new_workspace(0, Other::boxed(1)).unwrap();
    (m, a.tab, b.workspace, b.pane, b.tab)
}

#[test]
fn your_focus_stays_after_a_split_in_your_workspace() {
    let (mut m, ws, p) = one();
    let t = m.focused_tab().unwrap();
    let (before, ws_before) = focus_before(&m, ws);
    let right = m.split(p, Axis::Row, browser(Some(URL))).unwrap();
    keep_focus(&mut m, ws, p, right.pane, before, ws_before);
    assert_eq!(m.focused_tab(), Some(t));
}

#[test]
fn an_auto_open_in_another_workspace_moves_nothing_of_yours() {
    let (mut m, yours, b, bp, bt) = two();
    let (before, ws_before) = focus_before(&m, b);
    let right = m.split(bp, Axis::Row, browser(Some(URL))).unwrap();
    keep_focus(&mut m, b, bp, right.pane, before, ws_before);
    assert_eq!(m.focused_tab(), Some(yours), "your tab keeps the focus");
    assert_eq!(
        m.workspace(b).unwrap().focused,
        bp,
        "its terminal stays its focus"
    );
    assert_eq!(m.pane(bp).unwrap().active, bt);
    // "A new tab in this pane": the tab is shown there, but your workspace stays in front.
    let (before, ws_before) = focus_before(&m, b);
    let tab = m.add_tab(bp, browser(Some(URL))).unwrap();
    keep_focus(&mut m, b, bp, bp, before, ws_before);
    assert_eq!(m.focused_tab(), Some(yours));
    assert_eq!(m.pane(bp).unwrap().active, tab.tab);
}

#[test]
fn a_new_tab_in_your_own_pane_is_shown() {
    let (mut m, ws, p) = one();
    let (before, ws_before) = focus_before(&m, ws);
    let tab = m.add_tab(p, browser(Some(URL))).unwrap();
    keep_focus(&mut m, ws, p, p, before, ws_before);
    assert_eq!(m.focused_tab(), Some(tab.tab));
}

#[test]
fn a_new_tab_in_this_pane_reuses_its_own_tab_of_that_url() {
    let (mut m, ws, p) = one();
    assert_eq!(
        link_place(&m, ws, p, URL, OpenLinksIn::ThisPane, None, false, NEVER),
        LinkPlace::TabIn(p)
    );
    let open = m.add_tab(p, browser(Some(URL))).unwrap();
    assert_eq!(
        link_place(&m, ws, p, URL, OpenLinksIn::ThisPane, None, false, NEVER),
        LinkPlace::Select(open.tab)
    );
}

/// Chore 2026-12-30: an agent that changes a mockup and opens it again gets the tab it is in, loaded again.
#[test]
fn a_local_page_already_open_is_loaded_again_wherever_its_tab_is() {
    let page = "file:///x/my-app/mockup.html";
    let again = "file:///x/my-app/mockup.html?v=2#at=c";
    let (mut m, ws, p) = one();
    let right = m.split(p, Axis::Row, browser(Some(URL))).unwrap();
    let below = m
        .split(
            p,
            Axis::Column,
            browser(Some("file:///x/my-app/mockup.html#at=a")),
        )
        .unwrap();
    let place = |m: &Model, url, mode, last, used: &dyn Fn(TabId) -> u64| {
        link_place(m, ws, p, url, mode, last, false, used)
    };
    // In another pane than the one links go to, and at another part of it.
    for mode in [OpenLinksIn::Split, OpenLinksIn::ThisPane] {
        for url in [page, again] {
            let got = place(&m, url, mode, Some(right.pane), &NEVER);
            assert_eq!(got, LinkPlace::Refresh(below.tab), "{mode:?} {url}");
        }
    }
    // Two of it: the one where links go, else the last used.
    let second = m.add_tab(right.pane, browser(Some(page))).unwrap();
    let used = |t: TabId| u64::from(t == below.tab);
    let got = place(&m, again, OpenLinksIn::Split, Some(right.pane), &used);
    assert_eq!(got, LinkPlace::Refresh(second.tab));
    let got = place(&m, again, OpenLinksIn::Split, None, &used);
    assert_eq!(got, LinkPlace::Refresh(below.tab));
    // Another file, another workspace's tab, and your default browser: as ever.
    let other = "file:///x/my-app/other.html";
    let got = place(&m, other, OpenLinksIn::Split, Some(right.pane), &NEVER);
    assert_eq!(got, LinkPlace::TabIn(right.pane));
    let there = m.new_workspace(1, Other::boxed(2)).unwrap();
    let got = link_place(
        &m,
        there.workspace,
        there.pane,
        page,
        OpenLinksIn::Split,
        None,
        false,
        NEVER,
    );
    assert_eq!(got, LinkPlace::Split(there.pane));
    let got = place(&m, page, OpenLinksIn::Browser, None, &NEVER);
    assert_eq!(got, LinkPlace::Os);
    // A web page is shown, never loaded again: a form in it would be lost.
    let got = place(&m, URL, OpenLinksIn::Split, Some(right.pane), &NEVER);
    assert_eq!(got, LinkPlace::Select(right.tab));
    let got = place(
        &m,
        "https://example.com/docs?v=2",
        OpenLinksIn::Split,
        Some(right.pane),
        &NEVER,
    );
    assert_eq!(got, LinkPlace::TabIn(right.pane));
}
