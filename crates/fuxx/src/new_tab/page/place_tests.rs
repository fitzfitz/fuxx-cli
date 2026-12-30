use super::*;
use crate::layout_test_kit::{file, ok, term, web};
use crate::new_tab::page::tab_item::{Origin, Whereabouts};
use fuxx_workspace::model::split_tree::Axis;
use fuxx_workspace::tab::TabData;

fn page(from: Option<TabId>) -> Box<dyn TabData> {
    let mut origin = Origin::at(None, Whereabouts::default(), true);
    origin.tab = from;
    NewTabData::new(origin).boxed()
}

/// [a, page, b] with the page shown: the model, the pane, and the three tabs.
fn three() -> (Model, PaneId, [TabId; 3]) {
    let mut m = Model::new();
    let a = m.new_workspace(0, file("/w/a")).unwrap();
    let p = m.add_tab(a.pane, page(Some(a.tab))).unwrap();
    let b = m.add_tab(a.pane, file("/w/b")).unwrap();
    m.select_tab(p.tab);
    (m, a.pane, [a.tab, p.tab, b.tab])
}

fn bar(m: &Model, pane: PaneId) -> Vec<TabId> {
    m.pane(pane).unwrap().tabs.iter().map(|t| t.id).collect()
}

#[test]
fn one_page_per_pane() {
    let (mut m, pane, [a, p, b]) = three();
    assert_eq!(page_in(&m, pane), Some(p));
    m.select_tab(b);
    assert_eq!(page_in(&m, pane), Some(p), "behind another tab too");
    // Shown again from b: it is b's now.
    let mut origin = Origin::at(None, Whereabouts::default(), true);
    origin.tab = Some(b);
    assert!(retarget(&mut m, p, origin));
    assert_eq!(m.data_of::<NewTabData>(p).unwrap().origin.tab, Some(b));
    // Another pane has none; with two in one pane (one dragged there), the shown one.
    let other = m.split(pane, Axis::Row, file("/w/c")).unwrap();
    assert_eq!(page_in(&m, other.pane), None);
    let second = m.add_tab(pane, page(Some(a))).unwrap();
    assert_eq!(page_in(&m, pane), Some(second.tab));
    ok(&m);
}

#[test]
fn it_takes_the_pages_place() {
    let (mut m, pane, [a, p, b]) = three();
    let c = m.add_tab(pane, term(9)).unwrap().tab;
    assert!(take(&mut m, p, c, true));
    assert_eq!(bar(&m, pane), [a, c, b]);
    assert_eq!(m.focused_tab(), Some(c));
    ok(&m);
}

#[test]
fn it_takes_the_place_where_the_page_is_now() {
    let (mut m, pane, [a, p, b]) = three();
    let other = m.split(pane, Axis::Row, file("/w/c")).unwrap();
    // It opened in the first pane while the page was dragged to the front of the other one.
    let new = m.add_tab(pane, term(9)).unwrap().tab;
    m.move_tab(p, other.pane, 0).unwrap();
    assert!(take(&mut m, p, new, true));
    assert_eq!(bar(&m, pane), [a, b]);
    assert_eq!(bar(&m, other.pane), [new, other.tab]);
    assert_eq!(m.focused_tab(), Some(new));
    ok(&m);
}

#[test]
fn a_failed_open_keeps_the_page() {
    let (mut m, pane, [a, p, b]) = three();
    assert!(begin(&mut m, p));
    give_back(&mut m, p);
    assert_eq!(bar(&m, pane), [a, p, b]);
    assert_eq!(m.focused_tab(), Some(p));
    // The page closed while its tab was opening: that tab stays where it opened.
    let c = m.add_tab(pane, term(9)).unwrap().tab;
    m.close_tab(p);
    assert!(!take(&mut m, p, c, true));
    assert_eq!(bar(&m, pane), [a, b, c]);
}

#[test]
fn an_open_tab_picked_only_closes_the_page() {
    let (mut m, pane, [a, p, b]) = three();
    let far = m.new_workspace(1, web("https://a.dev")).unwrap();
    m.select_tab(p);
    // As the pick does: it is shown first.
    m.select_tab(b);
    assert!(take(&mut m, p, b, false));
    assert_eq!(bar(&m, pane), [a, b]);
    assert_eq!(m.focused_tab(), Some(b));
    let again = m.add_tab(pane, page(Some(a))).unwrap().tab;
    m.select_tab(far.tab);
    assert!(take(&mut m, again, far.tab, false));
    assert_eq!(bar(&m, pane), [a, b]);
    assert_eq!(bar(&m, far.pane), [far.tab]);
    assert_eq!(m.focused_tab(), Some(far.tab));
    ok(&m);
}

#[test]
fn a_second_pick_waits_for_the_first() {
    let (mut m, _, [_, p, _]) = three();
    assert!(begin(&mut m, p));
    assert!(!begin(&mut m, p), "Enter again while the terminal opens");
    give_back(&mut m, p);
    assert!(begin(&mut m, p), "it failed: another try");
    assert!(!begin(&mut m, TabId(999)), "a page that is gone");
}

#[test]
fn escape_goes_back_to_where_you_were() {
    let (mut m, pane, [a, p, b]) = three();
    assert!(back(&mut m, p));
    assert_eq!(bar(&m, pane), [a, b]);
    assert_eq!(m.focused_tab(), Some(a));
}

#[test]
fn escape_keeps_a_panes_last_tab() {
    let mut m = Model::new();
    let gone = m.new_workspace(0, term(1)).unwrap();
    let p = m.add_tab(gone.pane, page(Some(gone.tab))).unwrap().tab;
    m.close_tab(gone.tab);
    assert!(!back(&mut m, p));
    assert_eq!(bar(&m, gone.pane), [p]);
    // Its origin gone, another tab there: the page just closes.
    let b = m.add_tab(gone.pane, file("/w/b")).unwrap().tab;
    m.select_tab(p);
    assert!(back(&mut m, p));
    assert_eq!(bar(&m, gone.pane), [b]);
    ok(&m);
}

#[test]
fn a_tab_closed_since_it_was_listed_keeps_the_page() {
    let (mut m, pane, [a, p, b]) = three();
    assert!(begin(&mut m, p));
    m.close_tab(b);
    assert!(!take(&mut m, p, b, false));
    assert_eq!(bar(&m, pane), [a, p]);
    assert_eq!(m.focused_tab(), Some(p));
    assert!(begin(&mut m, p), "it takes picks again");
    ok(&m);
}

/// The page made with its workspace (⌘N), from `from`.
fn own_page(from: Option<TabId>) -> Box<dyn TabData> {
    let mut origin = Origin::at(None, Whereabouts::default(), true);
    origin.tab = from;
    NewTabData::with_workspace(origin).boxed()
}

#[test]
fn escape_closes_the_workspace_made_for_the_page() {
    let mut m = Model::new();
    let a = m.new_workspace(0, file("/w/a")).unwrap();
    let b = m.new_workspace(1, file("/w/b")).unwrap();
    m.select_tab(a.tab);
    let p = m.new_workspace(2, own_page(Some(a.tab))).unwrap();
    assert!(fills_workspace(&m, p.tab));
    assert!(back(&mut m, p.tab));
    assert!(m.workspace(p.workspace).is_none(), "its workspace is gone");
    assert_eq!(m.focused_tab(), Some(a.tab), "not {:?}", b.tab);
    ok(&m);
}

#[test]
fn escape_keeps_the_only_workspace() {
    let mut m = Model::new();
    let p = m.new_workspace(0, own_page(None)).unwrap();
    assert!(!back(&mut m, p.tab));
    assert_eq!(m.focused_tab(), Some(p.tab));
}

#[test]
fn a_workspace_with_more_in_it_is_not_the_pages() {
    // A tab beside the page: Escape closes the page alone.
    let mut m = Model::new();
    let a = m.new_workspace(0, file("/w/a")).unwrap();
    let p = m.new_workspace(1, own_page(Some(a.tab))).unwrap();
    let b = m.add_tab(p.pane, file("/w/b")).unwrap();
    m.select_tab(p.tab);
    assert!(!fills_workspace(&m, p.tab));
    assert!(back(&mut m, p.tab));
    assert_eq!(bar(&m, p.pane), [b.tab]);
    // A split beside it: the page is its pane's only tab, and stays.
    let q = m.new_workspace(2, own_page(Some(a.tab))).unwrap();
    m.split(q.pane, Axis::Row, file("/w/c")).unwrap();
    m.select_tab(q.tab);
    assert!(!fills_workspace(&m, q.tab));
    assert!(!back(&mut m, q.tab));
    ok(&m);
}

#[test]
fn what_is_picked_stays_in_the_pages_workspace() {
    let mut m = Model::new();
    let a = m.new_workspace(0, file("/w/a")).unwrap();
    let p = m.new_workspace(1, own_page(Some(a.tab))).unwrap();
    let t = m.add_tab(p.pane, term(9)).unwrap().tab;
    assert!(take(&mut m, p.tab, t, true));
    assert_eq!(m.locate(t), Some((p.workspace, p.pane)));
    // An open tab picked instead: the workspace made for the page goes with it.
    let q = m.new_workspace(2, own_page(Some(a.tab))).unwrap();
    m.select_tab(a.tab);
    assert!(take(&mut m, q.tab, a.tab, false));
    assert!(m.workspace(q.workspace).is_none());
    assert_eq!(m.focused_tab(), Some(a.tab));
    ok(&m);
}

#[test]
fn escape_waits_for_what_is_opening() {
    let mut m = Model::new();
    let a = m.new_workspace(0, file("/w/a")).unwrap();
    let p = m.new_workspace(1, own_page(Some(a.tab))).unwrap();
    assert!(begin(&mut m, p.tab));
    assert!(!back(&mut m, p.tab), "the terminal needs its place");
    assert_eq!(m.focused_tab(), Some(p.tab));
    give_back(&mut m, p.tab);
    assert!(back(&mut m, p.tab), "it didn't open");
    ok(&m);
}
