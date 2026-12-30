//! A browser tab's comments, without a page (the self-test `fuxx __pane-browser-probe` has the page's side).

use super::*;
use crate::tab::Asks;
use gpui::{Entity, TestAppContext, prelude::*};
use std::cell::RefCell;
use std::rc::Rc;

const HERE: &str = "http://a.test/";

/// A tab on `HERE` with agent tab 7 to send to, and what it hands over to send.
fn tab(cx: &mut TestAppContext) -> (Entity<BrowserTab>, Rc<RefCell<Vec<PageSend>>>) {
    let tab = cx.new(|cx| BrowserTab::new(TabId(1), Some(HERE.into()), false, cx));
    tab.update(cx, |tab, cx| {
        let asks = Asks {
            words: Some("Ask claude ⌘↵".into()),
            agents: vec![(TabId(7), "claude-1".into())],
            to: Some(TabId(7)),
            ..Asks::default()
        };
        tab.set_ask(asks, cx);
        tab.shown.url = HERE.into();
    });
    let handed = Rc::new(RefCell::new(vec![]));
    let seen = handed.clone();
    let told = cx.update(|cx| {
        cx.subscribe(&tab, move |_, event, _| {
            if let BrowserTabEvent::Send(send) = event {
                seen.borrow_mut().push(send.clone());
            }
        })
    });
    told.detach();
    (tab, handed)
}

/// Comment is pressed on `#name`.
fn comment_on(tab: &Entity<BrowserTab>, name: &str, cx: &mut TestAppContext) {
    let said = json!({ "kind": "comment", "pick": {
        "url": HERE, "title": "", "window": [800, 600],
        "element": { "selector": format!("#{name}"), "rect": { "x": 0, "y": 0, "width": 1, "height": 1 } },
    } });
    tab.update(cx, |tab, cx| {
        tab.picking.on = true;
        tab.on_said(&said, cx);
    });
}

/// `does` in the card, with `words`, of kept comment `number`, to agent tab `to`.
fn card(
    tab: &Entity<BrowserTab>,
    does: &str,
    words: &str,
    number: Option<u32>,
    to: Option<u64>,
    cx: &mut TestAppContext,
) {
    card_of(1, tab, does, words, number, to, cx);
}

/// The same in card `id`: each opened one has its own.
fn card_of(
    id: u64,
    tab: &Entity<BrowserTab>,
    does: &str,
    words: &str,
    number: Option<u32>,
    to: Option<u64>,
    cx: &mut TestAppContext,
) {
    let said = json!({ "kind": "card", "card": id, "url": HERE, "does": does, "number": number, "intent": "fix",
        "words": words, "to": to });
    tab.update(cx, |tab, cx| tab.on_said(&said, cx));
    cx.run_until_parked();
}

fn kept(tab: &Entity<BrowserTab>, cx: &mut TestAppContext) -> Vec<(u32, String)> {
    tab.update(cx, |tab, _| {
        let kept = tab.comments().iter();
        kept.map(|c| (c.number, c.words.clone())).collect()
    })
}

fn add(tab: &Entity<BrowserTab>, name: &str, words: &str, cx: &mut TestAppContext) {
    comment_on(tab, name, cx);
    card(tab, "add", words, None, Some(7), cx);
}

#[test]
fn send_hands_it_over_and_it_is_kept_until_it_went() {
    let mut cx = TestAppContext::single();
    let (tab, handed) = tab(&mut cx);
    add(&tab, "a", "one", &mut cx);
    card(&tab, "send", "one, really", Some(1), Some(7), &mut cx);
    {
        let handed = handed.borrow();
        assert_eq!(handed.len(), 1);
        assert_eq!(handed[0].to, SendTo::Tab(TabId(7)));
        assert_eq!(handed[0].text, "Fix: one, really");
        assert!(handed[0].parts[0].text.contains("Element: #a"));
    }
    // Pressed again before anyone answered: once.
    card(&tab, "send", "one, really", Some(1), Some(7), &mut cx);
    assert_eq!(handed.borrow().len(), 1);
    assert_eq!(kept(&tab, &mut cx), [(1, "one, really".into())]);
    tab.update(&mut cx, |tab, cx| tab.sent(cx));
    assert!(kept(&tab, &mut cx).is_empty());
}

#[test]
fn a_new_one_is_sent_without_being_kept() {
    let mut cx = TestAppContext::single();
    let (tab, handed) = tab(&mut cx);
    comment_on(&tab, "a", &mut cx);
    card(&tab, "send", "now", None, None, &mut cx);
    assert_eq!(handed.borrow()[0].to, SendTo::New);
    assert_eq!(handed.borrow()[0].text, "Fix: now");
    assert!(kept(&tab, &mut cx).is_empty());
    tab.update(&mut cx, |tab, cx| {
        tab.sent(cx);
        assert!(!tab.picking(), "it ends the picking");
    });
}

#[test]
fn a_closed_agent_tab_gets_nothing_and_nothing_is_lost() {
    let mut cx = TestAppContext::single();
    let (tab, handed) = tab(&mut cx);
    comment_on(&tab, "a", &mut cx);
    card(&tab, "send", "now", None, Some(8), &mut cx);
    assert!(handed.borrow().is_empty());
    // It closed while the message was on its way.
    card(&tab, "send", "now", None, Some(7), &mut cx);
    tab.update(&mut cx, |tab, _| tab.not_sent_closed());
    // Another is chosen: the part is still there.
    card(&tab, "send", "now", None, None, &mut cx);
    let handed = handed.borrow();
    assert_eq!(handed.len(), 2);
    assert_eq!(handed[0].parts, handed[1].parts);
}

#[test]
fn send_all_sends_every_kept_one_and_the_one_being_written() {
    let mut cx = TestAppContext::single();
    let (tab, handed) = tab(&mut cx);
    add(&tab, "a", "one", &mut cx);
    add(&tab, "b", "two", &mut cx);
    comment_on(&tab, "c", &mut cx);
    card(&tab, "send-all", "three", None, Some(7), &mut cx);
    let sent = handed.borrow()[0].clone();
    assert_eq!(sent.text, "1. Fix: one\n2. Fix: two\n3. Fix: three");
    assert_eq!(sent.parts.len(), 3);
    // One added meanwhile isn't one of them.
    add(&tab, "d", "four", &mut cx);
    tab.update(&mut cx, |tab, cx| tab.sent(cx));
    assert_eq!(kept(&tab, &mut cx), [(3, "four".into())]);
}

#[test]
fn send_all_without_words_sends_the_kept_ones() {
    let mut cx = TestAppContext::single();
    let (tab, handed) = tab(&mut cx);
    add(&tab, "a", "one", &mut cx);
    comment_on(&tab, "b", &mut cx);
    card(&tab, "send-all", "  ", None, Some(7), &mut cx);
    assert_eq!(handed.borrow()[0].text, "Fix: one");
}

#[test]
fn a_kept_one_is_changed_deleted_and_stays_through_a_reload() {
    let mut cx = TestAppContext::single();
    let (tab, _) = tab(&mut cx);
    add(&tab, "a", "one", &mut cx);
    add(&tab, "b", "two", &mut cx);
    card(&tab, "edit", "ONE", Some(1), Some(7), &mut cx);
    card(&tab, "edit", " ", Some(2), Some(7), &mut cx);
    assert_eq!(
        kept(&tab, &mut cx),
        [(1, "ONE".into()), (2, "two".into())],
        "nothing isn't a change"
    );
    card(&tab, "delete", "", Some(1), Some(7), &mut cx);
    assert_eq!(kept(&tab, &mut cx), [(2, "two".into())]);
    tab.update(&mut cx, |tab, cx| tab.notes_follow(true, cx));
    assert_eq!(kept(&tab, &mut cx), [(2, "two".into())]);
    tab.update(&mut cx, |tab, _| {
        tab.shown.url = "http://a.test/other".into()
    });
    assert!(kept(&tab, &mut cx).is_empty(), "another page's own");
}

#[test]
fn a_card_let_go_of_leaves_nothing() {
    let mut cx = TestAppContext::single();
    let (tab, handed) = tab(&mut cx);
    comment_on(&tab, "a", &mut cx);
    card(&tab, "closed", "half a w", None, Some(7), &mut cx);
    card(&tab, "add", "late", None, Some(7), &mut cx);
    assert!(kept(&tab, &mut cx).is_empty() && handed.borrow().is_empty());
}

#[test]
fn a_resolved_comment_is_gone_and_an_unknown_one_said() {
    let mut cx = TestAppContext::single();
    let (tab, _) = tab(&mut cx);
    add(&tab, "a", "one", &mut cx);
    add(&tab, "b", "two", &mut cx);
    let resolve = |number, cx: &mut TestAppContext| tab.update(cx, |t, cx| t.resolve(number, cx));
    assert!(resolve(1, &mut cx));
    assert_eq!(kept(&tab, &mut cx), [(2, "two".to_string())]);
    assert!(!resolve(1, &mut cx), "there is none any more");
    assert_eq!(kept(&tab, &mut cx), [(2, "two".to_string())]);
}

/// The page loaded again while the first was on its way, and another is being written.
#[test]
fn an_answer_is_its_own_card_s() {
    let mut cx = TestAppContext::single();
    let (tab, handed) = tab(&mut cx);
    comment_on(&tab, "a", &mut cx);
    card_of(1, &tab, "send", "one", None, Some(7), &mut cx);
    comment_on(&tab, "b", &mut cx);
    tab.update(&mut cx, |tab, cx| {
        tab.sent(cx);
        assert!(tab.picking(), "the other is still being written");
    });
    card_of(2, &tab, "send", "two", None, Some(7), &mut cx);
    let handed = handed.borrow();
    assert_eq!(handed.len(), 2);
    assert_eq!(handed[1].text, "Fix: two");
    assert!(handed[1].parts[0].text.contains("Element: #b"));
}

/// What can't be done with one card isn't said of the one on its way: its answer still counts.
#[test]
fn a_second_send_leaves_the_first_on_its_way() {
    let mut cx = TestAppContext::single();
    let (tab, handed) = tab(&mut cx);
    add(&tab, "a", "one", &mut cx);
    card_of(1, &tab, "send", "one", Some(1), Some(7), &mut cx);
    comment_on(&tab, "b", &mut cx);
    card_of(2, &tab, "send", "two", None, Some(7), &mut cx);
    card_of(2, &tab, "add", " ", None, Some(7), &mut cx);
    assert_eq!(handed.borrow().len(), 1);
    tab.update(&mut cx, |tab, cx| tab.sent(cx));
    assert!(kept(&tab, &mut cx).is_empty(), "the first is sent");
    card_of(2, &tab, "add", "two", None, Some(7), &mut cx);
    assert_eq!(kept(&tab, &mut cx), [(2, "two".into())]);
}

/// An agent opens the page again (2026-12-30) while you write a comment on it: it is loaded once your card is done with.
#[gpui::test]
fn a_page_opened_again_waits_for_the_comment_being_written(cx: &mut TestAppContext) {
    let waits = |tab: &Entity<BrowserTab>, cx: &mut TestAppContext| {
        tab.update(cx, |tab, _| tab.pending.take())
    };
    let again = |tab: &Entity<BrowserTab>, url: &str, cx: &mut TestAppContext| {
        tab.update(cx, |tab, cx| tab.show_again(url, cx));
    };
    const PAGE: &str = "file:///x/a.html";
    let (tab, _) = tab(cx);
    tab.update(cx, |tab, _| {
        tab.shown.url = PAGE.into();
        tab.pending = None;
    });
    // Nothing being written: at once.
    again(&tab, "file:///x/a.html?v=1", cx);
    assert_eq!(waits(&tab, cx).as_deref(), Some("file:///x/a.html?v=1"));
    // A card is open: after it is closed, and only the last address.
    comment_on(&tab, "save", cx);
    again(&tab, "file:///x/a.html?v=2", cx);
    again(&tab, "file:///x/a.html?v=3", cx);
    assert_eq!(waits(&tab, cx), None);
    card(&tab, "closed", "", None, None, cx);
    assert_eq!(waits(&tab, cx).as_deref(), Some("file:///x/a.html?v=3"));
    // Kept: the card is done with too.
    comment_on(&tab, "save", cx);
    again(&tab, "file:///x/a.html?v=4", cx);
    card(&tab, "add", "make it blue", None, Some(7), cx);
    assert_eq!(waits(&tab, cx).as_deref(), Some("file:///x/a.html?v=4"));
    // You went somewhere else meanwhile: you stay there.
    comment_on(&tab, "save", cx);
    again(&tab, "file:///x/a.html?v=5", cx);
    tab.update(cx, |tab, cx| tab.load("http://a.test/", true, cx));
    card(&tab, "closed", "", None, None, cx);
    assert_eq!(waits(&tab, cx).as_deref(), Some("http://a.test/"));
}
