use super::*;
use crate::terminal_layout::{TerminalData, TerminalLayout};
use fuxx_workspace::model::split_tree::Axis;
use fuxx_workspace::tab::TabData;

const URL: &str = "https://example.com/docs";

fn browser(url: Option<&str>) -> Box<dyn TabData> {
    crate::browser_tab_item::BrowserData::new(url.map(str::to_string)).boxed()
}

/// A workspace of one terminal pane.
fn one() -> (Model, WorkspaceId, PaneId) {
    let mut m = Model::new();
    let o = m.new_workspace(0, TerminalData::boxed(1)).unwrap();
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
    let b = m.new_workspace(0, TerminalData::boxed(2)).unwrap();
    let a = m.new_workspace(0, TerminalData::boxed(1)).unwrap();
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
fn an_auto_open_names_its_terminal_or_agent_tab() {
    let (mut m, ws, p) = one();
    let agent = m
        .add_tab(
            p,
            crate::agent_tab::tab_item::AgentData {
                provider: "claude".into(),
                cwd: "code/my-app".into(),
                conversation: None,
                mode: None,
                title: None,
                model: None,
                effort: None,
                classic: None,
                account: None,
                handle: None,
                renamed: None,
            }
            .boxed(),
        )
        .map(|o| o.tab);
    let _ = ws;
    let terminal = m.terminal_tab(1).unwrap();
    let agents = |n: u64| (n == 2).then_some(agent).flatten();
    let tab = |p: serde_json::Value| caller_tab(&m, agents, &p).map_err(|e| e.code);
    assert_eq!(tab(serde_json::json!({"caller": 1})), Ok(terminal));
    assert_eq!(tab(serde_json::json!({"agent": "a2"})), Ok(agent.unwrap()));
    assert_eq!(tab(serde_json::json!({"caller": 9})), Err("not_found"));
    assert_eq!(tab(serde_json::json!({"agent": "a7"})), Err("not_found"));
    assert_eq!(tab(serde_json::json!({"agent": "s1"})), Err("bad_request"));
    assert_eq!(tab(serde_json::json!({})), Err("bad_request"));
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
