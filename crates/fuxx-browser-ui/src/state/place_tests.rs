use fuxx_workspace::model::split_tree::Axis;

use super::*;

/// A test's page opens while the person is elsewhere: nothing moves under them.
#[test]
fn a_tab_nobody_asked_to_see_moves_nothing() {
    let page = |url: &str| BrowserData::new(Some(url.into()));
    let mut m = Model::new();
    let first = m.new_workspace(0, page("http://a.test").boxed()).unwrap();
    let beside = m
        .split(first.pane, Axis::Row, page("http://b.test").boxed())
        .unwrap();
    let shown = m
        .add_tab(beside.pane, page("http://c.test").boxed())
        .unwrap();
    m.select_tab(first.tab);
    let away = m.new_workspace(1, page("http://d.test").boxed()).unwrap();

    let added = add_beside(&mut m, beside.tab, BrowserData::of_guest("T1".into())).unwrap();
    assert_eq!(m.locate(added), Some((first.workspace, beside.pane)));
    assert_eq!(m.pane(beside.pane).unwrap().active, shown.tab);
    assert_eq!(m.workspace(first.workspace).unwrap().focused, first.pane);
    assert_eq!(m.focused_tab(), Some(away.tab));

    m.close_tab(beside.tab);
    assert_eq!(add_beside(&mut m, beside.tab, BrowserData::default()), None);
}
