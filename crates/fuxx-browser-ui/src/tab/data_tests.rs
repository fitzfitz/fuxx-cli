//! What the layout keeps of a browser tab, and what the file says.

use super::*;
use crate::tests_kit::Other;
use fuxx_workspace::model::Model;
use fuxx_workspace::tab::SavedTab;

fn url(m: &Model, tab: TabId) -> Option<String> {
    browser_of(m.tab(tab).expect("known").data.as_ref())
        .expect("a browser tab")
        .url
        .clone()
}

/// A page that changed writes its address into its tab's data (what the file saves and a restore reopens); a blank
/// page, or the same address, changes nothing.
#[test]
fn browser_url_change_updates_its_data() {
    let mut m = Model::new();
    let a = m.new_workspace(0, Other::boxed(1)).unwrap();
    let b = m.add_tab(a.pane, BrowserData::new(None).boxed()).unwrap();
    assert!(follow_page(&mut m, b.tab, "http://localhost:3000"));
    assert_eq!(url(&m, b.tab).as_deref(), Some("http://localhost:3000"));
    assert!(
        !follow_page(&mut m, b.tab, "http://localhost:3000"),
        "the same address"
    );
    assert!(
        !follow_page(&mut m, b.tab, "about:blank"),
        "a blank page keeps it"
    );
    assert!(!follow_page(&mut m, b.tab, ""), "no address keeps it");
    assert_eq!(url(&m, b.tab).as_deref(), Some("http://localhost:3000"));
    assert!(
        !follow_page(&mut m, a.tab, "http://x.test"),
        "not a browser tab"
    );
}

/// A browser tab saves as it always has: `{"kind":"browser"}` blank, `"url"` once it has one.
#[test]
fn a_browser_tab_saves_its_address_as_before() {
    let saved = |url: Option<&str>| {
        let data = BrowserData::new(url.map(str::to_string));
        let tab = SavedTab::from_data(&data, &mut fuxx_workspace::tab::SaveSink::default());
        serde_json::to_string(&tab).unwrap()
    };
    assert_eq!(saved(None), r#"{"kind":"browser"}"#);
    assert_eq!(
        saved(Some("https://docs.rs/gpui")),
        r#"{"kind":"browser","url":"https://docs.rs/gpui"}"#
    );
}

/// It goes with its page, which is gone when fuxx starts again.
#[test]
fn another_program_s_page_is_not_saved() {
    let mut data = BrowserData::of_guest("T1".into());
    data.url = Some("http://localhost:3000".into());
    let tab = SavedTab::from_data(&data, &mut fuxx_workspace::tab::SaveSink::default());
    assert_eq!(tab, None);
}
