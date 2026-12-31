use fuxx_browser::getting::Failed;

use super::*;

const TERMINAL: Caller = Caller::Terminal(3);

fn says(bar: EngineBar, has_tab: bool) -> String {
    no_chromium(&bar, has_tab, TERMINAL).message
}

#[test]
fn without_a_chromium_tab_one_line_says_why() {
    let shows = |getting| EngineBar {
        shows: Some(getting),
        ..EngineBar::default()
    };
    // WebKit is what there is, asked for or not.
    assert_eq!(says(EngineBar::default(), true), NOT_ON_WEBKIT);
    assert_eq!(says(shows(Getting::Offer), true), NOT_ON_WEBKIT);
    // It is on its way, or didn't come.
    let half = Getting::Chrome { at: 50, of: 100 };
    let downloading = says(shows(half), false);
    assert!(
        downloading.starts_with("Downloading Chromium"),
        "{downloading}"
    );
    let failed = says(shows(Getting::ChromeFailed(Failed::DiskFull)), true);
    assert!(failed.starts_with("Chromium didn't download:"), "{failed}");
    assert_eq!(
        says(shows(Getting::NotYet), true),
        "Chromium isn't downloaded yet."
    );
    let looks = EngineBar {
        looks: true,
        ..EngineBar::default()
    };
    assert!(says(looks, true).contains("isn't ready yet"));
    // It is there, and this workspace has no tab on it.
    let in_use = EngineBar {
        in_use: true,
        ..EngineBar::default()
    };
    assert!(says(in_use.clone(), true).contains("fuxx browser new-tab"));
    assert_eq!(says(in_use, false), TERMINAL.no_browser().message);
}

#[test]
fn a_test_s_pages_get_a_tab_each_up_to_ten() {
    let mut m = Model::new();
    let own = BrowserData::new(Some("http://localhost:3000".into()));
    let asked = m.new_workspace(0, own.boxed()).unwrap();
    let first = seats(&mut m, asked.tab, "T0").unwrap();
    assert_eq!(m.pane(asked.pane).unwrap().active, asked.tab);
    // Told of twice, it is there once.
    assert_eq!(seats(&mut m, asked.tab, "T0"), None);
    for n in 1..MOST {
        assert!(seats(&mut m, asked.tab, &format!("T{n}")).is_some(), "{n}");
    }
    assert_eq!(seats(&mut m, asked.tab, "T10"), None);
    // One that goes makes room.
    m.close_tab(first);
    assert!(seats(&mut m, asked.tab, "T10").is_some());
    assert_eq!(guests(&m).count(), MOST);
}
