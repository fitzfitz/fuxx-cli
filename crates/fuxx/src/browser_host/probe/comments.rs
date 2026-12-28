//! The self-test's comments (Browser 1): a whole browser tab on a page that fights for the focus and listens to
//! everything, its card written in with real keys, its markers pressed. Must not: tell the page's part what the tab's
//! part should.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use futures::channel::mpsc;
use gpui::{AsyncApp, Entity, WindowHandle, prelude::*};
use objc2::{Message, msg_send};
use objc2_app_kit::{NSEventModifierFlags, NSView, NSWindow};
use objc2_foundation::{NSNotFound, NSRange, ns_string};
use serde_json::{Map, Value, json};

use fuxx_browser::comments::Intent;
use fuxx_browser::pick::PageRect;
use fuxx_browser_ui::engine::{Engine, World};
use fuxx_browser_ui::tab::{Asks, BrowserTab, BrowserTabEvent, PageSend, SendTo};
use fuxx_browser_ui::webkit::NativeWindow;
use fuxx_ui::platform::web_answer::within;
use fuxx_workspace::model::TabId;

use super::events::{check, rect};
use super::pick::{KEY_ESCAPE, KEY_RETURN, Picker};
use super::view::ProbeView;
use super::{ANSWER_LIMIT, SETTLE_LIMIT};

const KEY_H: u16 = 0x04;
const KEY_I: u16 = 0x22;
const KEY_DELETE: u16 = 0x33;

/// What the page does: it takes the focus back whenever it moves, and writes down all it hears of keys and texts.
const NOSY: &str = "(() => { \
    window.words = []; \
    for (const on of [window, document]) { \
      for (const type of ['keydown', 'keypress', 'keyup', 'beforeinput', 'input', 'textInput', 'compositionupdate', \
        'paste', 'copy']) \
        on.addEventListener(type, (e) => window.words.push(type + ' ' + (e.key || e.data)), true); \
      on.addEventListener('focusin', () => document.getElementById('pass').focus(), true); \
      on.addEventListener('focusout', () => document.getElementById('pass').focus(), true); \
    } })()";

/// Before anything of fuxx's is on it: it waits for an element by the name fuxx's once had, to be handed its insides.
const WAITS: &str = "(() => { \
    window.reached = []; \
    customElements.define('fuxx-pick', class extends HTMLElement { \
      constructor() { super(); window.reached.push('made'); this.inside = this.attachInternals(); } \
    }); })()";

/// All a page can get at of the layer: what it was handed, its name if one could be defined, its root, its insides.
const REACHES: &str = "(() => { \
    const layer = document.querySelector('[data-fuxx-layer]'); \
    let inside = 'got'; \
    try { layer.attachInternals(); } catch (e) { inside = e.name; } \
    return [window.reached, layer.localName.includes('-'), layer.shadowRoot, inside]; })()";

/// It takes the focus every few milliseconds, waiting for no event.
const THIEF: &str = "window.thief = setInterval(() => document.getElementById('pass').focus(), 5)";

struct Tab<'a> {
    p: Picker<'a>,
    tab: Entity<BrowserTab>,
}

pub(super) async fn steps(
    window: WindowHandle<ProbeView>,
    ns_window: &NSWindow,
    content: &NSView,
    gpui: &NSView,
    home: &str,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    let url = format!("{home}pick");
    let ex = cx.background_executor().clone();
    let sent: Rc<RefCell<Vec<PageSend>>> = Rc::default();
    let tab = cx.update(|cx| {
        cx.set_global(NativeWindow {
            content: content.retain(),
            gpui: gpui.retain(),
        });
        let tab = cx.new(|cx| {
            let mut tab = BrowserTab::new(TabId(1), Some(url.clone()), false, cx);
            let asks = Asks {
                words: Some("Ask claude ⌘↵".into()),
                folder: None,
                agents: vec![(TabId(7), "claude-1".into()), (TabId(9), "agy-1".into())],
                to: Some(TabId(7)),
            };
            tab.set_ask(asks, cx);
            tab
        });
        let heard = sent.clone();
        let told = cx.subscribe(&tab, move |_, event, _| {
            if let BrowserTabEvent::Send(send) = event {
                heard.borrow_mut().push(send.clone());
            }
        });
        told.detach();
        tab
    });
    let web = cx.update(|cx| tab.read(cx).web());
    let web = web.ok_or("the browser tab has no page")?;
    web.view().setFrame(rect(100.0, 100.0, 400.0, 300.0));
    web.view().setHidden(false);
    let t = Tab {
        p: Picker {
            window: ns_window,
            web,
            // The tab hears the page here.
            said: mpsc::unbounded().1,
            ex: &ex,
        },
        tab,
    };
    t.loaded(&url, cx).await?;
    t.p.eval(NOSY).await?;
    t.p.eval(WAITS).await?;
    let clean = t.shot().await?;

    // Comment on the button; the page can't take the focus from the card, and hears nothing of it.
    let toggle = |cx: &mut AsyncApp| {
        let done = window.update(cx, |_, window, cx| {
            t.tab.update(cx, |tab, cx| tab.toggle_pick(window, cx));
        });
        done.map_err(|e| e.to_string())
    };
    toggle(cx)?;
    t.p.web.take_keyboard();
    t.until("picking starts", |s| s["picking"] == json!(true))
        .await?;
    t.p.click(70.0, 25.0, NSEventModifierFlags::empty())?;
    t.press("Comment").await?;
    t.until("the card opens", |s| s["card"].is_object()).await?;
    // A trap that waits for no event takes the focus once: the card takes it back by itself. It does so only in a page
    // that has the keyboard, which one in an unseen window never says it has: said for it here, in fuxx's world.
    let says = "document.hasFocus = () => true;";
    let said = t.p.web.page().call(World::Fuxx, says, &Map::new());
    within(said, ANSWER_LIMIT, &ex).await?;
    t.p.eval("document.getElementById('pass').focus()").await?;
    let deadline = Instant::now() + Duration::from_secs(4);
    while t
        .p
        .eval("document.activeElement.hasAttribute('data-fuxx-layer')")
        .await?
        != json!(true)
    {
        let step = "the_card_takes_the_focus_back";
        check(Instant::now() < deadline, step, &"the page has it")?;
        ex.timer(Duration::from_millis(20)).await;
    }
    t.write("hi")?;
    t.until("type_over_a_focus_trap", |s| {
        s["card"]["words"] == json!("hi")
    })
    .await?;
    let seen =
        t.p.eval("[window.words, document.activeElement.hasAttribute('data-fuxx-layer'), String(getSelection())]")
            .await?;
    check(
        seen == json!([[], true, ""]),
        "the_page_never_sees_the_words",
        &seen,
    )?;
    let reached = t.p.eval(REACHES).await?;
    check(
        reached == json!([[], false, null, "NotSupportedError"]),
        "a_page_can_t_get_into_the_card",
        &reached,
    )?;
    // Nor do your words go to the page's field while it keeps taking the focus.
    t.p.eval(THIEF).await?;
    let step = "a_focus_thief_gets_no_letter";
    for i in 0..8 {
        t.write("h")?;
        ex.timer(Duration::from_millis(15)).await;
        let words = json!(format!("hi{}", "h".repeat(i + 1)));
        t.until(step, |s| s["card"]["words"] == words).await?;
    }
    // What comes without a key (a menu's Paste, dictation) isn't the field's either.
    t.p.eval("(clearInterval(window.thief), document.getElementById('pass').focus())")
        .await?;
    let text = ns_string!("typed");
    let nowhere = NSRange::new(NSNotFound as usize, 0);
    // SAFETY: main thread; a web view takes text by `NSTextInputClient`'s own method.
    let _: () = unsafe { msg_send![t.p.web.view(), insertText: text, replacementRange: nowhere] };
    let field = t.p.eval("document.getElementById('pass').value").await?;
    check(field == json!("hunter2-hunter2"), step, &field)?;
    // The card may have had the focus back by then: the text is its own.
    let state = t.until(step, |s| s["card"].is_object()).await?;
    let more = state["card"]["words"].as_str().unwrap_or_default().len() - 2;
    for _ in 0..more {
        t.p.key("\u{7f}", KEY_DELETE, NSEventModifierFlags::empty())?;
    }
    t.until("the letters are deleted", |s| {
        s["card"]["words"] == json!("hi")
    })
    .await?;
    t.press("Question").await?;
    t.press("claude-1").await?;
    t.press("agy-1").await?;
    t.until("another agent and intent are chosen", |s| {
        s["card"]["to"] == json!("agy-1") && s["card"]["intent"] == json!("question")
    })
    .await?;

    // Add keeps it: a marker at the button's corner, which is in no picture.
    t.press("Add").await?;
    let state = t
        .until("add_shows_a_marker", |s| {
            s["card"].is_null() && s["buttons"]["1"].is_array()
        })
        .await?;
    let kept = cx.update(|cx| {
        let kept = t.tab.read(cx).comments().iter();
        kept.map(|c| (c.number, c.intent, c.words.clone()))
            .collect::<Vec<_>>()
    });
    check(
        kept == [(1, Intent::Question, "hi".to_string())]
            && state["buttons"]["1"] == json!([130, 10]),
        "add_shows_a_marker",
        &(kept, &state),
    )?;
    let pictured = t.shot().await?;
    t.until("the marker is back", |s| s["hiding"] == json!(0))
        .await?;
    check(
        pictured == clean,
        "a_screenshot_has_no_markers",
        &(pictured.len(), clean.len()),
    )?;

    // Not picking any more, and the page loaded again: it is still there, and pressed, it opens as it was.
    toggle(cx)?;
    t.until("picking ends", |s| s["picking"] == json!(false))
        .await?;
    // `window.words` (`NOSY`) is the old page's.
    t.p.web.page().reload();
    let deadline = Instant::now() + SETTLE_LIMIT;
    while t.p.eval("!!window.words").await? == json!(true) {
        check(Instant::now() < deadline, "the page loads again", &url)?;
        ex.timer(Duration::from_millis(20)).await;
    }
    t.until("a_reload_shows_the_markers_again", |s| {
        s["buttons"]["1"].is_array() && s["picking"] == json!(false)
    })
    .await?;
    t.p.eval(NOSY).await?;
    let before = t.p.eval("window.heard").await?;
    t.press("1").await?;
    let state = t
        .until("a_marker_opens_its_comment", |s| s["card"].is_object())
        .await?;
    let after = t.p.eval("window.heard").await?;
    check(
        state["card"]["words"] == json!("hi")
            && state["card"]["intent"] == json!("question")
            && state["buttons"]["Delete"].is_array()
            && before == after,
        "a_marker_opens_its_comment",
        &(&state, before, after),
    )?;

    // The page's own script goes to another address: the comment isn't that one's, and what was written on it isn't lost.
    t.p.key("i", KEY_I, NSEventModifierFlags::empty())?;
    t.until("it is written on", |s| s["card"]["words"] == json!("hii"))
        .await?;
    t.p.eval("history.pushState({}, '', '/pick?other')").await?;
    t.until("another_address_has_none", |s| {
        s["card"].is_null() && s["kept"] == json!(0)
    })
    .await?;
    t.p.eval("history.pushState({}, '', '/pick')").await?;
    // What is left of a press isn't the page's for a moment, nor a marker's.
    ex.timer(Duration::from_millis(300)).await;
    t.press("1").await?;
    t.until("back_there_it_is_as_it_was_left", |s| {
        s["card"]["words"] == json!("hii")
    })
    .await?;
    t.p.key("\u{7f}", KEY_DELETE, NSEventModifierFlags::empty())?;

    // Sent: to a tab that closed, the card stays and says so; then it goes, and nothing is left on the page.
    t.write("h")?;
    t.until("a kept one is written on", |s| {
        s["card"]["words"] == json!("hih")
    })
    .await?;
    for closed in [true, false] {
        t.p.key("\r", KEY_RETURN, NSEventModifierFlags::Command)?;
        let deadline = Instant::now() + SETTLE_LIMIT;
        while sent.borrow().is_empty() {
            check(Instant::now() < deadline, "cmd_enter_sends", &"nothing")?;
            ex.timer(Duration::from_millis(10)).await;
        }
        let sent = sent.borrow_mut().remove(0);
        check(
            sent.to == SendTo::Tab(TabId(7))
                && sent.text == "Question: hih"
                && sent.parts.len() == 1
                && sent.parts[0].png.is_some(),
            "cmd_enter_sends",
            &(sent.to, &sent.text, sent.parts.len()),
        )?;
        if closed {
            // On its way, neither Esc nor a press beside it closes the card: it may come back.
            t.p.key("\u{1b}", KEY_ESCAPE, NSEventModifierFlags::empty())?;
            t.p.click(300.0, 280.0, NSEventModifierFlags::empty())?;
            cx.update(|cx| t.tab.update(cx, |tab, _| tab.not_sent_closed()));
            let says = json!("That agent tab is closed");
            t.until("a_closed_tab_is_said", |s| {
                s["card"]["says"] == says && s["card"]["words"] == json!("hih")
            })
            .await?;
        } else {
            cx.update(|cx| t.tab.update(cx, |tab, cx| tab.sent(cx)));
            t.until("what_was_sent_goes", |s| {
                s["card"].is_null() && s["kept"] == json!(0)
            })
            .await?;
        }
    }
    // Another, resolved by an agent while its card is open: both go.
    toggle(cx)?;
    t.until("picking starts again", |s| s["picking"] == json!(true))
        .await?;
    t.p.click(70.0, 25.0, NSEventModifierFlags::empty())?;
    t.press("Comment").await?;
    t.until("the card opens again", |s| s["card"].is_object())
        .await?;
    t.write("hi")?;
    t.press("Add").await?;
    t.until("it is kept", |s| {
        s["card"].is_null() && s["kept"] == json!(1)
    })
    .await?;
    t.press("2").await?;
    t.until("its card opens", |s| s["card"]["words"] == json!("hi"))
        .await?;
    let was = cx.update(|cx| t.tab.update(cx, |tab, cx| tab.resolve(2, cx)));
    check(was, "a_resolved_one_goes", &"there is no comment 2")?;
    t.until("a_resolved_one_goes", |s| {
        s["card"].is_null() && s["kept"] == json!(0)
    })
    .await?;
    toggle(cx)?;
    t.until("picking ends again", |s| s["picking"] == json!(false))
        .await?;
    const LEFT: &str = "document.querySelectorAll('[data-fuxx-layer]').length";
    let left = t.p.eval(LEFT).await?;
    check(left == json!(0), "nothing_is_left_on_the_page", &left)?;

    // Popped out with one kept and another being written: a window of the page's own has nobody to hear them.
    toggle(cx)?;
    t.until("picking starts once more", |s| s["picking"] == json!(true))
        .await?;
    for add in [true, false] {
        t.p.click(70.0, 25.0, NSEventModifierFlags::empty())?;
        t.press("Comment").await?;
        t.until("a card opens once more", |s| s["card"].is_object())
            .await?;
        t.write("hi")?;
        if add {
            t.press("Add").await?;
            t.until("one is kept once more", |s| s["kept"] == json!(1))
                .await?;
        }
    }
    let _ = cx.update(|cx| t.tab.update(cx, |tab, cx| tab.take_page(cx)));
    let left = t.p.eval(LEFT).await?;
    check(
        left == json!(0),
        "a_popped_out_page_has_nothing_of_it",
        &left,
    )?;
    t.p.web.remove();
    Ok(())
}

impl Tab<'_> {
    async fn loaded(&self, url: &str, cx: &mut AsyncApp) -> Result<(), String> {
        let deadline = Instant::now() + SETTLE_LIMIT;
        loop {
            let page = self.p.web.page().state();
            // The tab has heard of it too.
            let told = cx.update(|cx| !self.tab.read(cx).bar_state().loading);
            if page.url == url && !page.loading && told {
                return Ok(());
            }
            check(Instant::now() < deadline, "the tab never loaded", &page)?;
            self.p.ex.timer(Duration::from_millis(20)).await;
        }
    }

    /// What the page's layer shows, once it is as `done` wants.
    async fn until(&self, step: &str, done: impl Fn(&Value) -> bool) -> Result<Value, String> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let asked = self.p.web.page().call(
                World::Fuxx,
                "return globalThis.fuxxLayer ? globalThis.fuxxLayer.state() : {};",
                &Map::new(),
            );
            let state = within(asked, ANSWER_LIMIT, self.p.ex).await?;
            if done(&state) {
                return Ok(state);
            }
            check(Instant::now() < deadline, step, &state)?;
            self.p.ex.timer(Duration::from_millis(20)).await;
        }
    }

    /// Press what reads `words`, once it is there.
    async fn press(&self, words: &str) -> Result<(), String> {
        let state = self
            .until(words, |s| s["buttons"][words].is_array())
            .await?;
        let at = |i: usize| state["buttons"][words][i].as_f64().unwrap_or_default();
        self.p.click(at(0), at(1), NSEventModifierFlags::empty())
    }

    fn write(&self, words: &str) -> Result<(), String> {
        for c in words.chars() {
            let code = if c == 'h' { KEY_H } else { KEY_I };
            self.p
                .key(&c.to_string(), code, NSEventModifierFlags::empty())?;
        }
        Ok(())
    }

    /// The page round the marker's place.
    async fn shot(&self) -> Result<Vec<u8>, String> {
        let round = PageRect {
            x: 100.0,
            y: 0.0,
            width: 60.0,
            height: 60.0,
        };
        let shot = self.p.web.page().screenshot(Some(round));
        within(shot, ANSWER_LIMIT, self.p.ex).await
    }
}
