//! The typing sign: a working remote tab's topic, every 4 s, and only while it works.

use super::*;
use crate::fixture::{TAB, TOPIC, flying, view};
use crate::{OpenAsk, Out, TabView};
use fuxx_base::ids::TabId;
use fuxx_wire::status::Status;

fn working() -> TabView {
    view()
}

fn with_status(status: Status) -> TabView {
    TabView { status, ..view() }
}

fn asking() -> TabView {
    TabView {
        ask: Some(OpenAsk::Permission {
            id: "p1".into(),
            what: "Run cargo test".into(),
            detail: None,
        }),
        ..view()
    }
}

#[test]
fn working_tab_gets_a_typing_sign() {
    let mut r = flying();
    r.observe(TAB, &working());
    assert_eq!(r.typing(0), vec![Out::Typing { topic: TOPIC }]);
}

#[test]
fn not_again_within_four_seconds() {
    let mut r = flying();
    r.observe(TAB, &working());
    assert_eq!(r.typing(0).len(), 1);
    assert!(r.typing(TYPING_EVERY_MS - 1).is_empty());
    assert_eq!(
        r.typing(TYPING_EVERY_MS),
        vec![Out::Typing { topic: TOPIC }]
    );
}

#[test]
fn waiting_done_or_idle_tab_gets_none() {
    for status in [Status::Waiting, Status::Done, Status::Idle] {
        let mut r = flying();
        r.observe(TAB, &with_status(status));
        assert!(r.typing(0).is_empty(), "{status:?}");
    }
    let mut r = flying();
    r.observe(TAB, &asking());
    assert!(r.typing(0).is_empty());
}

#[test]
fn stops_when_the_tab_waits() {
    let mut r = flying();
    r.observe(TAB, &working());
    assert_eq!(r.typing(0).len(), 1);
    r.observe(TAB, &asking());
    assert!(r.typing(5_000).is_empty());
}

#[test]
fn never_observed_tab_gets_none() {
    let mut r = flying();
    assert!(r.typing(0).is_empty());
}

#[test]
fn off_or_topicless_tab_gets_none() {
    let mut r = flying();
    r.observe(TAB, &working());
    r.tab_off(TAB);
    assert!(r.typing(0).is_empty());

    let other = TabId(2);
    r.tab_on(other, "docs", "claude");
    r.observe(other, &working());
    assert!(r.typing(0).is_empty());
}
