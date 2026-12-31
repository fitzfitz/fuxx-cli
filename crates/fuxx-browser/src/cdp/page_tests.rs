//! A page followed from what Chrome said of it: the messages are Chrome 159's own, cut to what is read.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::*;
use crate::dialog::{Asks, Reply};

const FRAME: &str = "D9DE";

fn page() -> PageModel {
    let mut page = PageModel::default();
    page.begins(FRAME);
    page
}

/// Each message heard in turn; what each meant.
fn hears(page: &mut PageModel, said: &[(&str, Value)]) -> Vec<Heard> {
    let now = Instant::now();
    let heard = said.iter();
    heard
        .filter_map(|(method, params)| page.hears(method, params, now))
        .collect()
}

fn context(id: u64, name: &str, main: bool) -> (&'static str, Value) {
    let aux =
        json!({"isDefault": main, "type": if main {"default"} else {"isolated"}, "frameId": FRAME});
    let context = json!({"id": id, "uniqueId": format!("{id}.1"), "name": name, "auxData": aux});
    (
        "Runtime.executionContextCreated",
        json!({ "context": context }),
    )
}

fn starts() -> Vec<(&'static str, Value)> {
    vec![
        ("Page.frameStartedNavigating", json!({"frameId": FRAME})),
        ("Page.frameStartedLoading", json!({"frameId": FRAME})),
        ("Network.requestWillBeSent", asks_for(FRAME, "L1", "L1")),
    ]
}

fn asks_for(frame: &str, request: &str, loader: &str) -> Value {
    json!({"frameId": frame, "requestId": request, "loaderId": loader, "type": "Document"})
}

fn arrives(url: &str) -> Vec<(&'static str, Value)> {
    vec![
        ("Runtime.executionContextsCleared", json!({})),
        (
            "Page.frameNavigated",
            json!({"frame": {"id": FRAME, "url": url}}),
        ),
        context(3, "", true),
        context(4, "fuxx", false),
        ("Page.domContentEventFired", json!({"timestamp": 1.0})),
        ("Page.loadEventFired", json!({"timestamp": 1.0})),
    ]
}

fn stops() -> (&'static str, Value) {
    ("Page.frameStoppedLoading", json!({"frameId": FRAME}))
}

fn history(entries: &[(&str, &str)], at: usize) -> Value {
    let entries: Vec<_> = entries
        .iter()
        .enumerate()
        .map(|(i, (url, title))| json!({"id": 10 + i, "url": url, "title": title}))
        .collect();
    json!({"currentIndex": at, "entries": entries})
}

/// A page that is there: `http://a.test/`, called A.
fn arrived() -> PageModel {
    let mut page = page();
    page.leaves(Some("http://a.test/"));
    hears(&mut page, &starts());
    hears(&mut page, &arrives("http://a.test/"));
    page.sent(&Ok(json!({"frameId": FRAME, "loaderId": "L1"})));
    hears(&mut page, &[stops()]);
    page.settles(Some(&history(
        &[("about:blank", ""), ("http://a.test/", "A")],
        1,
    )));
    page
}

#[test]
fn a_page_loads() {
    let mut page = page();
    assert_eq!((page.url(), page.loading()), ("", false));
    page.leaves(Some("http://a.test/#part"));
    assert!(page.loading(), "from the moment it is sent");
    assert_eq!(page.requested(), Some("http://a.test/#part"));
    hears(&mut page, &starts());
    let frame = json!({"id": FRAME, "url": "http://a.test/", "urlFragment": "#part"});
    let heard = hears(
        &mut page,
        &[("Page.frameNavigated", json!({"frame": frame}))],
    );
    assert_eq!(heard, [Heard::Arrived { awake: false }]);
    assert_eq!(page.url(), "http://a.test/#part");
    page.sent(&Ok(json!({"loaderId": "L1"})));
    assert_eq!(hears(&mut page, &[stops()]), [Heard::Stopped]);
    assert!(
        page.loading(),
        "its title and its place in the history are still asked for"
    );
    page.settles(Some(&history(
        &[("about:blank", ""), ("http://a.test/", "A page")],
        1,
    )));
    assert_eq!(
        (page.title(), page.loading(), page.error()),
        ("A page", false, None)
    );
    assert_eq!(
        page.can_go(),
        (false, false),
        "the blank page it began as is no page to go back to"
    );
}

#[test]
fn what_a_frame_in_it_does_is_not_the_page() {
    let mut page = arrived();
    let other = json!({"frame": {"id": "F2", "parentId": FRAME, "url": "http://ad.test/"}});
    let heard = hears(
        &mut page,
        &[
            ("Page.frameStartedLoading", json!({"frameId": "F2"})),
            ("Network.requestWillBeSent", asks_for("F2", "L2", "L2")),
            ("Page.frameNavigated", other),
            ("Page.frameStoppedLoading", json!({"frameId": "F2"})),
        ],
    );
    assert_eq!(heard, []);
    assert_eq!((page.url(), page.loading()), ("http://a.test/", false));
}

#[test]
fn a_redirect_is_where_it_ends() {
    let mut page = page();
    page.leaves(Some("http://a.test/old"));
    hears(&mut page, &starts());
    hears(&mut page, &arrives("http://a.test/new"));
    assert_eq!(page.url(), "http://a.test/new");
    assert_eq!(page.requested(), Some("http://a.test/old"));
}

#[test]
fn a_refused_connection_says_why() {
    let mut page = arrived();
    hears(&mut page, &starts());
    let failed = json!({"requestId": "2", "type": "Document", "errorText": "net::ERR_CONNECTION_REFUSED", "canceled": false});
    let frame = json!({"id": FRAME, "url": "chrome-error://chromewebdata/", "unreachableUrl": "http://a.test:9/"});
    hears(
        &mut page,
        &[
            ("Network.loadingFailed", failed),
            ("Page.frameNavigated", json!({"frame": frame})),
        ],
    );
    assert_eq!(page.error(), None, "not while it still loads");
    hears(&mut page, &[stops()]);
    page.settles(Some(&history(&[("http://a.test:9/", "a.test")], 0)));
    assert_eq!(
        page.error(),
        Some("the page failed to load: connection refused")
    );
    assert_eq!((page.url(), page.title()), ("http://a.test:9/", ""));
    // Sent on, it is no longer said.
    page.leaves(None);
    page.sent(&Ok(json!({})));
    assert_eq!(page.error(), None);
}

#[test]
fn a_page_that_was_not_let_go_stays() {
    let mut page = arrived();
    page.leaves(Some("file:///etc/hosts"));
    hears(&mut page, &starts());
    let failed = json!({"type": "Document", "errorText": "net::ERR_ABORTED", "canceled": true});
    hears(&mut page, &[("Network.loadingFailed", failed), stops()]);
    page.sent(&Ok(
        json!({"loaderId": "L9", "errorText": "net::ERR_ABORTED"}),
    ));
    page.settles(None);
    assert_eq!(
        (page.url(), page.title(), page.loading(), page.error()),
        ("http://a.test/", "A", false, None)
    );
}

#[test]
fn a_file_to_download_is_no_page() {
    let mut page = arrived();
    page.leaves(Some("http://a.test/big.zip"));
    page.sent(&Ok(
        json!({"loaderId": "L9", "errorText": "net::ERR_ABORTED", "isDownload": true}),
    ));
    assert_eq!(
        page.error(),
        Some("the page failed to load: it is a file to download")
    );
}

#[test]
fn the_page_before_does_not_speak_for_the_one_sent_for() {
    let mut page = arrived();
    page.leaves(Some("http://b.test/"));
    page.leaves(Some("http://c.test/"));
    page.sent(&Ok(json!({"errorText": "net::ERR_ABORTED"})));
    hears(&mut page, &[stops()]);
    page.settles(Some(&history(&[("http://a.test/", "A")], 0)));
    assert!(page.loading(), "the second is still on its way");
}

#[test]
fn a_part_of_the_same_page_loads_nothing() {
    let mut page = arrived();
    page.leaves(Some("http://a.test/#b"));
    let within = json!({"frameId": FRAME, "url": "http://a.test/#b"});
    let heard = hears(&mut page, &[("Page.navigatedWithinDocument", within)]);
    assert_eq!(heard, [Heard::Changed]);
    page.sent(&Ok(json!({"frameId": FRAME})));
    assert_eq!((page.url(), page.loading()), ("http://a.test/#b", false));
}

#[test]
fn a_script_that_changes_the_address_loads_nothing() {
    let mut page = arrived();
    let started = ("Page.frameStartedLoading", json!({"frameId": FRAME}));
    let within = json!({"frameId": FRAME, "url": "http://a.test/two"});
    assert_eq!(hears(&mut page, &[started]), []);
    assert!(!page.loading(), "Chrome says it starts for this too");
    hears(&mut page, &[("Page.navigatedWithinDocument", within)]);
    assert_eq!(
        hears(&mut page, &[stops()]),
        [Heard::Stopped],
        "it can go back now"
    );
    assert_eq!((page.url(), page.loading()), ("http://a.test/two", false));
}

#[test]
fn it_loads_from_when_another_document_is_asked_for() {
    let mut page = arrived();
    let mut asked = asks_for(FRAME, "R7", "L1");
    let said = [("Network.requestWillBeSent", asked.clone())];
    assert_eq!(hears(&mut page, &said), [], "a part of the page there is");
    asked["requestId"] = json!("L1");
    let said = [("Network.requestWillBeSent", asked)];
    assert_eq!(hears(&mut page, &said), [Heard::Changed]);
    assert!(page.loading());
}

#[test]
fn it_goes_back_and_forward_where_there_is_somewhere() {
    let mut page = arrived();
    let three = [
        ("about:blank", ""),
        ("http://a.test/", "A"),
        ("http://a.test/b", "B"),
        ("http://a.test/c", "C"),
    ];
    page.settles(Some(&history(&three, 2)));
    assert_eq!(page.can_go(), (true, true));
    assert_eq!((page.entry(-1), page.entry(1)), (Some(11), Some(13)));
    page.settles(Some(&history(&three, 1)));
    assert_eq!((page.entry(-1), page.entry(1)), (None, Some(12)));
}

#[test]
fn a_reload_kills_the_worlds() {
    let mut page = arrived();
    assert_eq!(
        (page.world(false), page.world(true)),
        (Some("3.1"), Some("4.1"))
    );
    page.leaves(None);
    hears(
        &mut page,
        &[("Runtime.executionContextsCleared", json!({}))],
    );
    assert_eq!((page.world(false), page.world(true)), (None, None));
    // A frame's worlds are not the page's.
    let (method, mut other) = context(8, "fuxx", false);
    other["context"]["auxData"]["frameId"] = json!("F2");
    hears(&mut page, &[(method, other)]);
    assert_eq!(page.world(true), None);
    let heard = hears(
        &mut page,
        &[context(5, "", true), context(6, "fuxx", false)],
    );
    assert_eq!(heard, [Heard::World, Heard::World]);
    assert_eq!(
        (page.world(false), page.world(true)),
        (Some("5.1"), Some("6.1"))
    );
    // One that goes by itself.
    let gone = json!({"executionContextId": 6, "executionContextUniqueId": "6.1"});
    hears(&mut page, &[("Runtime.executionContextDestroyed", gone)]);
    assert_eq!(page.world(true), None);
}

#[test]
fn only_fuxx_s_world_speaks_for_fuxx() {
    let mut page = arrived();
    let says = |context: u64, name: &str, payload: &str| {
        let call = json!({"name": name, "payload": payload, "executionContextId": context});
        [("Runtime.bindingCalled", call)]
    };
    assert_eq!(
        hears(&mut page, &says(4, SAYS, r#"{"kind":"stopped"}"#)),
        [Heard::Said(json!({"kind": "stopped"}))]
    );
    assert_eq!(hears(&mut page, &says(3, SAYS, r#"{"kind":"x"}"#)), []);
    assert_eq!(hears(&mut page, &says(4, SAYS, "no JSON")), []);
    // A title set later: Chrome tells nobody, so fuxx's script does.
    assert_eq!(
        hears(&mut page, &says(4, TITLED, "Later")),
        [Heard::Changed]
    );
    assert_eq!(page.title(), "Later");
    assert_eq!(hears(&mut page, &says(4, TITLED, "Later")), []);
}

#[test]
fn fuxx_s_world_asks_for_a_script_s_text() {
    let mut page = arrived();
    let says = |context: u64, payload: &str| {
        let call = json!({"name": READS, "payload": payload, "executionContextId": context});
        [("Runtime.bindingCalled", call)]
    };
    let asks = r#"{"id":3,"url":"http://a.test/x.js"}"#;
    let reads = Heard::Reads {
        id: 3,
        url: "http://a.test/x.js".into(),
    };
    assert_eq!(hears(&mut page, &says(4, asks)), [reads]);
    assert_eq!(hears(&mut page, &says(3, asks)), [], "not the page");
    for file in ["file:///etc/hosts", "chrome://version"] {
        let asks = json!({"id": 4, "url": file}).to_string();
        assert_eq!(hears(&mut page, &says(4, &asks)), [], "{file}");
    }
}

/// Chrome drops what a page says as it is left: whether fuxx's layer was up in it is known from before.
#[test]
fn a_page_that_is_left_is_known_to_have_had_fuxx_s_layer() {
    let mut page = arrived();
    let wakes = |awake: &str| {
        let call = json!({"name": WAKES, "payload": awake, "executionContextId": 4});
        [("Runtime.bindingCalled", call)]
    };
    let frame = json!({"frame": {"id": FRAME, "url": "http://b.test/"}});
    let arrives = [("Page.frameNavigated", frame)];
    assert_eq!(hears(&mut page, &wakes("true")), []);
    assert_eq!(hears(&mut page, &arrives), [Heard::Arrived { awake: true }]);
    assert_eq!(
        hears(&mut page, &arrives),
        [Heard::Arrived { awake: false }]
    );
    hears(&mut page, &wakes("true"));
    hears(&mut page, &wakes("false"));
    assert_eq!(
        hears(&mut page, &arrives),
        [Heard::Arrived { awake: false }]
    );
}

fn asks(kind: &str) -> (&'static str, Value) {
    let asks = json!({"url": "http://a.test:3000/x", "message": "Sure?", "type": kind, "defaultPrompt": "Ada"});
    ("Page.javascriptDialogOpening", asks)
}

#[test]
fn a_question_is_held_until_it_is_answered() {
    let mut page = arrived();
    assert_eq!(hears(&mut page, &[asks("prompt")]), [Heard::Asked]);
    let dialog = page.dialog().unwrap();
    assert_eq!(
        (dialog.host.as_str(), dialog.words.as_str(), &dialog.asks),
        ("a.test:3000", "Sure?", &Asks::Prompt { text: "Ada".into() })
    );
    // OK without a word of its own is what the prompt began with.
    let said = page.replied(&Reply::Accept(None), Instant::now());
    assert_eq!(said, Some(json!({"accept": true, "promptText": "Ada"})));
    assert_eq!(page.dialog(), None);
    assert_eq!(page.replied(&Reply::Dismiss, Instant::now()), None);
    // Answered by somebody else (a test at the door).
    hears(&mut page, &[asks("confirm")]);
    let closed = json!({"result": true});
    assert_eq!(
        hears(&mut page, &[("Page.javascriptDialogClosed", closed)]),
        [Heard::Asked]
    );
    assert_eq!(page.dialog(), None);
}

#[test]
fn a_page_that_insists_is_told_to_stop_until_it_loads_again() {
    let mut page = arrived();
    let mut now = Instant::now();
    for time in 0..4 {
        let (method, params) = asks("confirm");
        assert_eq!(page.hears(method, &params, now), Some(Heard::Asked));
        assert_eq!(page.dialog().unwrap().insists, time == 3);
        let reply = if time < 3 {
            Reply::Dismiss
        } else {
            Reply::Stop
        };
        page.replied(&reply, now);
        now += Duration::from_millis(10);
    }
    assert_eq!(hears(&mut page, &[asks("alert")]), [Heard::Answers(false)]);
    assert_eq!(page.dialog(), None);
    hears(&mut page, &arrives("http://a.test/"));
    assert_eq!(hears(&mut page, &[asks("alert")]), [Heard::Asked]);
}

#[test]
fn leaving_is_never_asked_about() {
    let mut page = arrived();
    assert_eq!(
        hears(&mut page, &[asks("beforeunload")]),
        [Heard::Answers(true)]
    );
    assert_eq!(page.dialog(), None);
}

#[test]
fn a_question_does_not_wait_for_what_it_holds_up() {
    let mut page = arrived();
    page.leaves(None);
    hears(&mut page, &arrives("http://a.test/"));
    hears(&mut page, &[stops(), asks("confirm")]);
    assert!(!page.loading());
}

#[test]
fn a_crash_is_said_until_it_loads_again() {
    let mut page = arrived();
    let heard = hears(
        &mut page,
        &[
            ("Runtime.executionContextsCleared", json!({})),
            ("Inspector.targetCrashed", json!({})),
        ],
    );
    assert_eq!(heard, [Heard::Crashed]);
    assert_eq!(page.error(), Some("the page crashed: load it again"));
    assert_eq!((page.loading(), page.world(true)), (false, None));
    page.leaves(None);
    hears(&mut page, &arrives("http://a.test/"));
    hears(&mut page, &[stops()]);
    page.settles(None);
    assert_eq!(page.error(), None);
}

#[test]
fn a_browser_that_is_gone_leaves_only_the_address() {
    let mut page = arrived();
    hears(&mut page, &[asks("confirm")]);
    page.ends("Chromium stopped: load the page again");
    assert_eq!((page.url(), page.loading()), ("http://a.test/", false));
    assert_eq!(page.error(), Some("Chromium stopped: load the page again"));
    assert_eq!((page.can_go(), page.dialog()), ((false, false), None));
}

#[test]
fn a_page_whose_browser_never_came_still_knows_where_it_was_to_go() {
    let mut page = PageModel::default();
    page.leaves(Some("http://a.test/"));
    page.ends("Chromium stopped: load the page again");
    assert_eq!((page.url(), page.comes_back_to()), ("", "http://a.test/"));
    assert_eq!(arrived().comes_back_to(), "http://a.test/");
    assert_eq!(PageModel::default().comes_back_to(), "");
}

#[test]
fn a_frame_of_the_stream_is_a_picture_and_its_size() {
    let size = json!({"deviceWidth": 400, "deviceHeight": 300.5, "pageScaleFactor": 1});
    let mut frame = json!({"data": "/9j/", "metadata": size, "sessionId": 7});
    assert_eq!(Frame::of("Page.frameNavigated", &mut frame), None);
    assert_eq!(
        Frame::of(FRAMES, &mut frame),
        Some(Frame {
            data: "/9j/".into(),
            size: (400.0, 300.5),
            scale: 1.0,
            ack: 7
        })
    );
    // One made for no phone, on a phone: all of its width is seen, small.
    let small = json!({"deviceWidth": 390, "deviceHeight": 844, "pageScaleFactor": 0.5});
    let small = Frame::of(
        FRAMES,
        &mut json!({"data": "/9j/", "metadata": small, "sessionId": 8}),
    );
    let small = small.unwrap();
    assert_eq!((small.size, small.scale), ((780.0, 1688.0), 0.5));
    // Its page's model has nothing to say of it.
    assert_eq!(hears(&mut arrived(), &[(FRAMES, frame)]), []);
    assert_eq!(Frame::of(FRAMES, &mut json!({"sessionId": 7})), None);
}

#[test]
fn any_frame_says_what_the_hands_in_it_come_to() {
    let said =
        json!({"name": HANDS, "payload": r#"{"pointer":"pointer"}"#, "executionContextId": 77});
    assert_eq!(
        hears(&mut arrived(), &[("Runtime.bindingCalled", said)]),
        [Heard::Hands(Told::Pointer("pointer".into()))]
    );
}

#[test]
fn a_link_for_a_new_window_opens_here() {
    let mut page = arrived();
    let opens = |url: &str| json!({"url": url, "windowName": "_blank", "userGesture": true});
    assert_eq!(
        hears(&mut page, &[("Page.windowOpen", opens("https://b.test/"))]),
        [Heard::Opens("https://b.test/".into())]
    );
    assert_eq!(
        hears(
            &mut page,
            &[("Page.windowOpen", opens("file:///etc/hosts"))]
        ),
        []
    );
}

#[test]
fn what_makes_no_sense_changes_nothing() {
    let mut page = arrived();
    for method in [
        "Page.frameNavigated",
        "Page.navigatedWithinDocument",
        "Runtime.executionContextCreated",
        "Runtime.bindingCalled",
        "Page.javascriptDialogOpening",
        "Page.screencastFrame",
        "Page.windowOpen",
        "Some.thingNew",
    ] {
        for params in [Value::Null, json!([]), json!({"frame": 3, "context": "x"})] {
            assert_eq!(hears(&mut page, &[(method, params)]), [], "{method}");
        }
    }
    assert_eq!(page.url(), "http://a.test/");
}

#[test]
fn a_page_does_not_know_it_is_headless() {
    let version = json!({"product": "Chrome/159.0.8154.113", "userAgent": "Mozilla/5.0 (Macintosh) HeadlessChrome/159.0.0.0 Safari/537.36"});
    let told = user_agent(&version, "arm");
    assert_eq!(
        told["userAgent"],
        "Mozilla/5.0 (Macintosh) Chrome/159.0.0.0 Safari/537.36"
    );
    let hints = &told["userAgentMetadata"];
    assert_eq!(
        hints["brands"][1],
        json!({"brand": "Google Chrome", "version": "159"})
    );
    assert_eq!(
        hints["fullVersionList"][0],
        json!({"brand": "Chromium", "version": "159.0.8154.113"})
    );
    assert_eq!(hints["mobile"], false);
    // Edge says so.
    let edge = json!({"product": "Edg/159.0.1.2", "userAgent": "HeadlessChrome/159.0.0.0 Safari/537.36 HeadlessEdg/159.0.0.0"});
    let told = user_agent(&edge, "x86");
    assert_eq!(
        told["userAgent"],
        "Chrome/159.0.0.0 Safari/537.36 Edg/159.0.0.0"
    );
    assert_eq!(
        told["userAgentMetadata"]["brands"][1]["brand"],
        "Microsoft Edge"
    );
}
