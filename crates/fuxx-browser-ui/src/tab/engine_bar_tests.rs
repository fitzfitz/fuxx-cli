use fuxx_browser::getting::Failed;
use gpui::TestAppContext;

use super::*;
use crate::tab::BrowserTab;
use fuxx_workspace::model::TabId;

fn said(getting: Getting) -> (String, Vec<&'static str>) {
    let (words, buttons) = line(&getting);
    (words, buttons.iter().map(|b| b.label()).collect())
}

#[test]
fn each_line_says_what_is_so_and_what_can_be_done() {
    let is = |getting, words: &str, buttons: &[&str]| {
        assert_eq!(said(getting), (words.to_string(), buttons.to_vec()));
    };
    is(
        Getting::Offer,
        "Chromium: a better browser, and Playwright tests in fuxx.",
        &["Enable Chromium", "Keep WebKit"],
    );
    is(Getting::Plugin, "Downloading Chromium…", &["Cancel"]);
    is(
        Getting::Chrome {
            at: 84_000_000,
            of: 202_000_000,
        },
        "Downloading Chromium… 84 of 202 MB",
        &["Cancel"],
    );
    is(
        Getting::PluginFailed("fuxx couldn't reach GitHub.".into()),
        "Chromium didn't download: fuxx couldn't reach GitHub.",
        &["Try again", "Keep WebKit"],
    );
    is(
        Getting::NotYet,
        "Chromium isn't downloaded yet.",
        &["Download", "Keep WebKit"],
    );
    is(Getting::Stopped, "Chromium stopped.", &["Reload"]);
}

#[test]
fn a_download_that_failed_says_why() {
    let lost = |at, of| Failed::Lost { at, of };
    let whys = [
        (
            lost(84_000_000, Some(202_000_000)),
            "the connection was lost at 84 of 202 MB.",
        ),
        (lost(0, None), "the connection was lost."),
        (
            Failed::Server(503),
            "the server answered with an error (503).",
        ),
        (
            Failed::NoRoom { free: 600_000_000 },
            "it needs about 1 GB free, and there is 0.6 GB.",
        ),
        (Failed::DiskFull, "the disk is full."),
        (Failed::Damaged, "the download was damaged."),
        (Failed::WontStart, "Chromium couldn't start."),
    ];
    for (failed, why) in whys {
        let (words, buttons) = said(Getting::ChromeFailed(failed));
        assert_eq!(words, format!("Chromium didn't download: {why}"));
        assert_eq!(buttons, ["Try again", "Keep WebKit"]);
    }
}

/// An update, or another browser: the engine in use stays, whatever comes of it.
#[test]
fn with_a_chromium_in_use_nothing_goes_back_to_webkit() {
    let bar = |getting| EngineBar {
        shows: Some(getting),
        in_use: true,
        looks: false,
    };
    let labels = |bar: EngineBar| -> Vec<_> {
        let said = bar.says().expect("a line");
        said.1.iter().map(|b| b.label()).collect()
    };
    let failed = Getting::ChromeFailed(Failed::Damaged);
    assert_eq!(labels(bar(failed)), ["Try again", "Cancel"]);
    let chrome = Getting::Chrome { at: 1, of: 2 };
    assert_eq!(labels(bar(chrome)), ["Cancel"]);
}

#[gpui::test]
fn every_tab_says_the_same_until_it_is_answered(cx: &mut TestAppContext) {
    let tab = |id, cx: &mut TestAppContext| {
        cx.new(|cx| BrowserTab::new(TabId(id), Some("http://a.test/".into()), false, cx))
    };
    let tabs = [tab(1, cx), tab(2, cx)];
    let says = |cx: &TestAppContext| {
        let each = tabs.each_ref();
        each.map(|t| cx.read(|cx| t.read(cx).engine_says(cx).map(|(words, _)| words)))
    };
    assert_eq!(says(cx), [None, None], "fuxx has said nothing");
    cx.set_global(EngineBar {
        shows: Some(Getting::NotYet),
        ..EngineBar::default()
    });
    let words = Some("Chromium isn't downloaded yet.".to_string());
    assert_eq!(says(cx), [words.clone(), words]);
    cx.set_global(EngineBar::default());
    assert_eq!(says(cx), [None, None]);
}
