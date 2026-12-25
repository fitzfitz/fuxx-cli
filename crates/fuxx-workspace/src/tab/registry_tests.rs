use fuxx_base::ids::TabId;
use serde_json::{Map, Value};

use super::fake_tests::{FakeData, FakeHost, FakeView, load};
use super::{Kind, TabData, TabHandle, TabItem, TabRegistry, data_as};

fn facts(host: &FakeHost, tab: TabId, data: &dyn TabData, _: &gpui::App) -> String {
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
    Box::new(gpui::AppContext::new(cx, |_| FakeView {
        focus,
        keep: false,
        closed: false,
    }))
}

fn registry() -> TabRegistry<FakeHost> {
    let mut r = TabRegistry::default();
    r.register(Kind {
        name: FakeView::KIND,
        load,
        make_view,
        facts,
    });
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
    let cx = gpui::TestAppContext::single();
    cx.update(|cx| {
        let r = registry();
        let host = FakeHost {
            titles: vec!["x".into()],
        };
        let data = FakeData {
            path: "/w/b".into(),
            wide: false,
        };
        assert_eq!(
            r.facts(&host, TabId(3), &data, cx).as_deref(),
            Some("1 /w/b #3")
        );
    });
}
