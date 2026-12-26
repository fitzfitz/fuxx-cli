use fuxx_base::ids::TabId;
use serde_json::{Map, Value};

use super::fake_tests::{FakeData, FakeHost, FakeView, load, seat_reads};
use super::{Kind, TabData, TabHandle, TabItem, TabRegistry, data_as};

fn facts(host: &FakeHost, tab: TabId, data: &dyn TabData) -> String {
    let path = data_as::<FakeData>(data).map_or("?", |d| d.path.as_str());
    format!("{} {path} #{}", host.titles.len(), tab.0)
}

fn make_view(
    _: &mut FakeHost,
    _: TabId,
    _: &dyn TabData,
    _: &mut gpui::Window,
    cx: &mut gpui::Context<FakeHost>,
) -> Box<dyn TabHandle> {
    let focus = cx.focus_handle();
    Box::new(gpui::AppContext::new(cx, |_| <FakeView>::new(focus)))
}

fn registry() -> TabRegistry<FakeHost> {
    let mut r = TabRegistry::default();
    r.register(Kind::new(<FakeView>::KIND, load, make_view, facts));
    r
}

fn map(text: &str) -> Map<String, Value> {
    serde_json::from_str(text).unwrap()
}

#[test]
fn registry_loads_a_known_kind_only() {
    let r = registry();
    assert!(r.knows("fake"));
    assert!(!r.knows("notebook"));
    let data = r.load("fake", &map(r#"{"path":"/w/a"}"#)).expect("loads");
    assert_eq!(
        data_as::<FakeData>(data.as_ref()).map(|d| d.path.as_str()),
        Some("/w/a")
    );
    assert!(r.load("notebook", &map("{}")).is_none());
}

#[test]
fn registry_answers_facts_by_kind() {
    let r = registry();
    let host = FakeHost {
        titles: vec!["x".into()],
    };
    let data = FakeData {
        path: "/w/b".into(),
        wide: false,
    };
    assert_eq!(
        r.facts(&host, TabId(3), &data).as_deref(),
        Some("1 /w/b #3")
    );
}

fn close_it(
    _: &mut FakeHost,
    _: TabId,
    _: bool,
    _: &mut gpui::Window,
    _: &mut gpui::Context<FakeHost>,
) {
}

fn rename_it(_: &mut FakeHost, _: TabId, _: &mut gpui::Window, _: &mut gpui::Context<FakeHost>) {}

fn busy(host: &FakeHost, _: TabId, _: &gpui::App) -> bool {
    !host.titles.is_empty()
}

/// A kind may close its own tabs (an agent asks first while it works), rename them, and say when closing one ends
/// work (Close Tab then asks, with that line, when the person wants it to); by default none: the host closes it plainly,
/// without asking, and it has no name to change.
#[test]
fn a_kind_may_close_rename_and_ask_for_its_own_tabs() {
    let r = registry();
    let plain = r.kind(<FakeView>::KIND).expect("registered");
    assert!(plain.close.is_none() && plain.rename.is_none() && plain.busy.is_none());
    let mut r = TabRegistry::<FakeHost>::default();
    r.register(
        Kind::new(<FakeView>::KIND, load, make_view, facts)
            .closes_with(close_it)
            .renames_with(rename_it)
            .asks_while(busy),
    );
    let own = r.kind(<FakeView>::KIND).expect("registered");
    assert!(own.close.is_some() && own.rename.is_some());
    let cx = gpui::TestAppContext::single();
    let host = FakeHost {
        titles: vec!["x".into()],
    };
    assert_eq!(
        cx.update(|cx| own.busy.map(|b| b(&host, TabId(1), cx))),
        Some(true)
    );
}

/// A made kind reads what it loads; a seated one (its host has its view before its tab) says so itself, and the registry
/// neither loads nor makes it. A kind nobody registered reads nothing.
#[test]
fn reads_answers_for_made_and_seated_kinds() {
    let mut r = registry();
    r.register(Kind::seated("seat", seat_reads, facts));
    assert!(r.reads("fake", &map(r#"{"path":"/w/a"}"#)));
    assert!(!r.reads("fake", &map("{}")), "its path is missing");
    assert!(r.reads("seat", &map(r#"{"place":2}"#)));
    assert!(!r.reads("seat", &map(r#"{"place":"two"}"#)));
    assert!(!r.reads("notebook", &map("{}")));
    assert!(r.load("seat", &map(r#"{"place":2}"#)).is_none());
    assert!(r.kind("seat").expect("registered").make_view().is_none());
    assert!(r.kind("fake").expect("registered").make_view().is_some());
}

fn take_paths(
    _: &mut FakeHost,
    _: TabId,
    _: crate::drag::PathDrop,
    _: &mut gpui::Window,
    _: &mut gpui::Context<FakeHost>,
) {
}

/// Paths dropped on a tab go to its kind, when it takes them.
#[test]
fn a_kind_may_take_dropped_paths() {
    let kind = || Kind::new(<FakeView>::KIND, load, make_view, facts);
    assert!(kind().takes_paths.is_none());
    assert!(kind().takes_paths(take_paths).takes_paths.is_some());
}
