use super::*;
use fuxx_terminal_ui::layout::TerminalData;
use fuxx_workspace::model::PaneId;
use fuxx_workspace::model::split_tree::Axis;

/// A browser tab pops out, takes the palette's page rows, and leaves the right sidebar on what it followed.
#[test]
fn a_browser_tab_pops_out_and_keeps_what_was_followed() {
    let f = browser_facts(None);
    assert_eq!(f.scope, crate::palette_items::Focused::Browser);
    assert_eq!(f.follow, crate::right_sidebar::Follow::Keep);
    assert!(f.pops_out && !f.attachable);
    assert_eq!(f.classic, None);
    assert_eq!(f.mark, None);
}

/// Workspace one: terminal s1 alone in its pane; workspace two: s2.
fn two_workspaces() -> (Model, PaneId, PaneId) {
    let mut m = Model::new();
    let one = m.new_workspace(0, TerminalData::boxed(1)).unwrap();
    let two = m.new_workspace(1, TerminalData::boxed(2)).unwrap();
    (m, one.pane, two.pane)
}

fn browser() -> Box<dyn TabData> {
    fuxx_browser_ui::tab::BrowserData::new(None).boxed()
}

#[test]
fn an_agent_s_browser_is_its_workspace_s_browser_tab_else_a_split_of_its_pane() {
    let (mut m, pane, other) = two_workspaces();
    let never = |_| 0;
    // No browser tab yet: split the agent's pane to the right.
    assert_eq!(agent_place(&m, 1, never), Some(BrowserPlace::Split(pane)));
    // Another workspace's browser tab isn't the agent's.
    let theirs = m.add_tab(other, browser()).unwrap().tab;
    assert_eq!(agent_place(&m, 1, never), Some(BrowserPlace::Split(pane)));
    assert_eq!(agent_place(&m, 2, never), Some(BrowserPlace::Reuse(theirs)));
    // A browser tab anywhere in the agent's workspace (here in a pane split beside it).
    let first = m.split(pane, Axis::Row, browser()).unwrap();
    assert_eq!(
        agent_place(&m, 1, never),
        Some(BrowserPlace::Reuse(first.tab))
    );
    // Two of them: the most recently used; a tie goes to the first in reading order.
    let second = m.add_tab(pane, browser()).unwrap().tab;
    assert_eq!(
        agent_place(&m, 1, never),
        Some(BrowserPlace::Reuse(second)),
        "the agent's own pane reads first"
    );
    let used = |t: TabId| if t == first.tab { 5 } else { 2 };
    assert_eq!(
        agent_place(&m, 1, used),
        Some(BrowserPlace::Reuse(first.tab))
    );
    // A terminal no tab shows: nowhere.
    assert_eq!(agent_place(&m, 9, never), None);
    // The person's (⇧⌘B): the focused workspace's, else a split of the focused pane.
    let (m, pane, _) = two_workspaces();
    let ws = m.workspaces()[0].id;
    assert_eq!(
        browser_place(&m, ws, pane, never),
        BrowserPlace::Split(pane)
    );
}
