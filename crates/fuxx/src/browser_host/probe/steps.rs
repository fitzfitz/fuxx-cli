//! The self-test itself: each step in order, each checked, and the report.

use std::time::Instant;

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{AsyncApp, point, px};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSEventType, NSResponder, NSView};
use objc2_foundation::NSSize;
use serde_json::{Value, json};

use fuxx_browser_ui::engine::EngineEvent;
use fuxx_browser_ui::surface::Surface;
use fuxx_browser_ui::webkit::{NativeWindow, PaneWebView, native_frame};
use fuxx_browser_ui::window::probe::serve_probe_pages;
use fuxx_browser_ui::window::{BarLook, Browser};
use fuxx_ui::platform::reduce_motion;
use fuxx_ui::platform::web_answer::within;

use super::hands::{Cocoa, Hands};
use super::*;

impl Probe {
    pub(super) async fn run(&self, before: &[isize], cx: &mut AsyncApp) -> Result<Value, String> {
        let started = Instant::now();
        let ex = cx.background_executor().clone();
        let home = format!("http://127.0.0.1:{}/", serve_probe_pages()?);

        // GPUI's window and view, found the way fuxx finds its main window.
        let ns_window =
            reduce_motion::window_opened_since(before).ok_or("GPUI's window wasn't found")?;
        let content = ns_window
            .contentView()
            .ok_or("GPUI's window has no content view")?;
        let gpui_view = content
            .subviews()
            .iter()
            .find(|v| class_name(v) == "GPUIView")
            .ok_or("GPUI's view isn't in the content view")?;
        self.web.attach(&content, &gpui_view);
        let order: Vec<String> = content.subviews().iter().map(|v| class_name(&v)).collect();
        check(
            order.len() == 2 && order[0] == "GPUIView",
            "the web view sits above GPUI's view",
            &order,
        )?;
        let web: &NSView = self.web.view();

        // 1. Placing: one frame puts the web view exactly over the placeholder.
        self.draw(cx)?;
        let (viewport, gpui_scale) = self
            .window
            .update(cx, |_, w, _| (w.viewport_size(), w.scale_factor()))
            .map_err(|e| e.to_string())?;
        let content_size = content.bounds().size;
        check(
            content_size.height == f64::from(f32::from(viewport.height))
                && content_size.width == f64::from(f32::from(viewport.width)),
            "GPUI's viewport is the content view's size",
            &(content_size, viewport),
        )?;
        let placed = self
            .placed
            .get()
            .ok_or("the placeholder was never placed")?;
        check(placed == first_place(), "the placeholder's bounds", &placed)?;
        let frame = web.frame();
        check(
            frame == native_frame(placed, viewport.height)
                && frame == rect(100.0, 220.0, 400.0, 300.0),
            "the web view covers the placeholder",
            &frame,
        )?;
        let backing_scale = ns_window.backingScaleFactor();
        let backing = web.convertRectToBacking(web.bounds()).size;
        check(
            backing.width == frame.size.width * backing_scale
                && backing.height == frame.size.height * backing_scale,
            "AppKit applies the backing scale itself",
            &(backing, backing_scale),
        )?;

        // 2. The placeholder moves and grows: the next frame follows, not before.
        self.window
            .update(cx, |v, _, cx| {
                v.placeholder = second_place();
                cx.notify();
            })
            .map_err(|e| e.to_string())?;
        let before_frame = web.frame();
        self.draw(cx)?;
        let after_frame = web.frame();
        check(
            before_frame == frame && after_frame == native_frame(second_place(), viewport.height),
            "the web view follows a bounds change on the next frame",
            &(before_frame, after_frame),
        )?;

        // 3. The window grows taller: the top stays put between frames (the autoresizing mask),
        // and the next frame agrees.
        ns_window.setContentSize(NSSize::new(f64::from(CONTENT.0), TALLER));
        let between = web.frame();
        let tall = px(TALLER as f32);
        self.draw(cx)?;
        let after_resize = web.frame();
        let viewport_after = self
            .window
            .update(cx, |_, w, _| w.viewport_size())
            .map_err(|e| e.to_string())?;
        check(
            viewport_after.height == tall
                && between == native_frame(second_place(), tall)
                && after_resize == between,
            "the web view keeps its place through a window resize",
            &(between, after_resize, viewport_after),
        )?;

        // 4. An overlay over the placeholder: GPUI draws it beneath the web view, which covers
        // it (and takes its clicks), until the hide rule hides the web view.
        let o = overlay_place();
        let overlay_middle = to_content(o.center(), TALLER);
        self.window
            .update(cx, |v, _, cx| {
                v.overlay = true;
                cx.notify();
            })
            .map_err(|e| e.to_string())?;
        self.draw(cx)?;
        let covered = hit(&content, overlay_middle, web);
        self.window
            .update(cx, |v, _, cx| {
                v.hide_under_overlay = true;
                cx.notify();
            })
            .map_err(|e| e.to_string())?;
        self.draw(cx)?;
        let hidden = web.isHidden();
        let uncovered = hit(&content, overlay_middle, web);
        self.window
            .update(cx, |v, _, cx| {
                v.overlay = false;
                cx.notify();
            })
            .map_err(|e| e.to_string())?;
        self.draw(cx)?;
        let shown_again = !web.isHidden();
        check(
            covered == "web view" && hidden && uncovered == "GPUIView" && shown_again,
            "the hide rule",
            &(&covered, hidden, &uncovered, shown_again),
        )?;

        let over = self.over_the_page(&content, cx)?;

        // 5. A page, and scripts: the page is laid out at the placeholder's size. The page's
        // events go to a channel, as a browser tab's do.
        let (events_tx, mut events_rx) = futures::channel::mpsc::unbounded::<EngineEvent>();
        self.web.listen(events_tx);
        self.web.page().load(&home);
        let deadline = Instant::now() + SETTLE_LIMIT;
        loop {
            // SAFETY: main thread; plain property reads.
            let (loading, url) = unsafe {
                (
                    self.web.view().isLoading(),
                    self.web.view().URL().and_then(|u| u.absoluteString()),
                )
            };
            if !loading && url.is_some_and(|u| u.to_string() == home) {
                break;
            }
            check(Instant::now() < deadline, "the page never loaded", &home)?;
            ex.timer(LOAD_POLL).await;
        }
        let title = within(self.web.page().eval("document.title"), ANSWER_LIMIT, &ex).await?;
        check(title == json!("fuxx probe"), "eval title", &title)?;
        let page_size = within(
            self.web.page().eval("[innerWidth, innerHeight]"),
            ANSWER_LIMIT,
            &ex,
        )
        .await?;
        check(
            page_size == json!([520, 260]),
            "the page is the placeholder's size",
            &page_size,
        )?;

        // 6. Shortcuts. AppKit offers a ⌘ key to the key window's views first
        // (`performKeyEquivalent:` down the view tree), then to the main menu; the probe does
        // the same, as its window can't be the key window.
        ns_window.makeFirstResponder(Some(&gpui_view));
        let gpui_has_keys = self.key(&ns_window, "w", KEY_W, &ex).await?;
        ns_window.makeFirstResponder(Some(web));
        let page_has_keyboard = first_responder_is(&ns_window, web);
        check(
            page_has_keyboard,
            "the page takes the keyboard",
            &page_has_keyboard,
        )?;
        let mut page_has_keys = serde_json::Map::new();
        for (name, chars, code) in [
            ("cmd-w", "w", KEY_W),
            ("cmd-t", "t", KEY_T),
            ("cmd-n", "n", KEY_N),
            ("cmd-1", "1", KEY_1),
        ] {
            page_has_keys.insert(name.into(), self.key(&ns_window, chars, code, &ex).await?);
        }
        let menu = {
            let before = self.actions.borrow().len();
            let event = key_event(&ns_window, "w", KEY_W, NSEventModifierFlags::Command)?;
            let app = NSApplication::sharedApplication(self.mtm);
            // SAFETY: main thread; NSApplication's main menu (GPUI's), asked as AppKit asks it.
            let handled: bool = unsafe {
                let menu: Option<Retained<AnyObject>> = msg_send![&app, mainMenu];
                match menu {
                    Some(menu) => msg_send![&menu, performKeyEquivalent: &*event],
                    None => false,
                }
            };
            json!({ "handled": handled, "actions": self.actions.borrow()[before..] })
        };
        // GPUI answers a key equivalent from what has GPUI's focus, whichever view has AppKit's:
        // a terminal's ⌘C would win over the page's.
        let terminal = self.focused_context("Terminal", cx)?;
        let terminal_cmd_c = self.key(&ns_window, "c", KEY_C, &ex).await?;
        let browser_tab = self.focused_context("BrowserTab", cx)?;
        let browser_cmd_c = self.key(&ns_window, "c", KEY_C, &ex).await?;
        let browser_cmd_w = self.key(&ns_window, "w", KEY_W, &ex).await?;
        let gpui_focus = json!({
            "terminal_context": { "focused": terminal, "cmd-c": terminal_cmd_c },
            "browser_tab_context": {
                "focused": browser_tab,
                "cmd-c": browser_cmd_c,
                "cmd-w": browser_cmd_w,
            },
        });
        // Typing: a plain key goes to the page (the first responder), never past GPUI.
        within(
            self.web
                .page()
                .eval("document.getElementById('name').focus(), document.activeElement.id"),
            ANSWER_LIMIT,
            &ex,
        )
        .await?;
        let keys_before = self.keys.borrow().len();
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            ns_window.sendEvent(&*plain_key_event(&ns_window, kind, "x", KEY_X)?);
        }
        ex.timer(RESEND_WAIT).await;
        let field = within(
            self.web
                .page()
                .eval("document.getElementById('name').value"),
            ANSWER_LIMIT,
            &ex,
        )
        .await?;
        let typing = json!({
            "page_field": field,
            "gpui_keys": self.keys.borrow()[keys_before..],
            "page_still_has_keyboard": first_responder_is(&ns_window, web),
        });
        // 7. The mouse. AppKit sends mouse moves through the window; does GPUI see them over
        // the web view, and beside it, while the page has the keyboard?
        let over_page = to_content(second_place().center(), TALLER);
        let beside_page = to_content(point(px(20.0), px(20.0)), TALLER);
        let page_keyboard_moves = json!({
            "over_page": self.mouse_moved(&ns_window, &content, over_page)?,
            "beside_page": self.mouse_moved(&ns_window, &content, beside_page)?,
        });

        // The fix to try: the web view offers each key equivalent to GPUI's view first, and
        // passes it the mouse moves.
        self.web.route_events_to(&gpui_view);
        let mut routed = serde_json::Map::new();
        for (name, chars, code) in [
            ("cmd-w", "w", KEY_W),
            ("cmd-t", "t", KEY_T),
            ("cmd-n", "n", KEY_N),
            ("cmd-1", "1", KEY_1),
            ("cmd-c", "c", KEY_C),
        ] {
            routed.insert(name.into(), self.key(&ns_window, chars, code, &ex).await?);
        }
        let still_page = first_responder_is(&ns_window, web);

        // 7. The mouse, continued: with the web view passing GPUI its mouse moves (routing on
        // since the keys above), then with GPUI holding the keyboard.
        let page_keyboard_moves_routed = json!({
            "over_page": self.mouse_moved(&ns_window, &content, over_page)?,
            "beside_page": self.mouse_moved(&ns_window, &content, beside_page)?,
        });
        ns_window.makeFirstResponder(Some(&gpui_view));
        let gpui_keyboard_moves = json!({
            "over_page": self.mouse_moved(&ns_window, &content, over_page)?,
            "beside_page": self.mouse_moved(&ns_window, &content, beside_page)?,
        });
        // A click beside the page while the page has the keyboard: who has it afterwards?
        ns_window.makeFirstResponder(Some(web));
        self.click(&ns_window, &content, beside_page)?;
        let after_click_beside = responder_name(&ns_window, web, &gpui_view);
        ns_window.makeFirstResponder(Some(&gpui_view));
        self.click(&ns_window, &content, over_page)?;
        let after_click_on_page = responder_name(&ns_window, web, &gpui_view);

        // 8. What browser tabs rely on (Task 4).
        let mut events = Vec::new();
        while let Ok(event) = events_rx.try_recv() {
            events.push(format!("{event:?}"));
        }
        let navigation_told = events.iter().any(|e| e == "Changed");
        check(navigation_told, "the page's navigations are told", &events)?;
        // Same-document changes: `pushState` and a title set after load are no navigations, but
        // the page still tells (it is watched, not polled).
        while events_rx.try_recv().is_ok() {}
        within(
            self.web
                .page()
                .eval("history.pushState({}, '', '/pushed'), location.href"),
            ANSWER_LIMIT,
            &ex,
        )
        .await?;
        ex.timer(LOAD_POLL).await;
        let mut push_told = false;
        while let Ok(event) = events_rx.try_recv() {
            push_told |= event == EngineEvent::Changed;
        }
        let pushed_url = self.web.page().state().url;
        let (push_back, _) = self.web.page().can_go();
        within(
            self.web.page().eval("document.title = 'retitled'"),
            ANSWER_LIMIT,
            &ex,
        )
        .await?;
        ex.timer(LOAD_POLL).await;
        let mut title_told = false;
        while let Ok(event) = events_rx.try_recv() {
            title_told |= event == EngineEvent::Changed;
        }
        let retitled = self.web.page().state().title;
        check(
            push_told
                && pushed_url.ends_with("/pushed")
                && push_back
                && title_told
                && retitled == "retitled",
            "pushState and a late title are told",
            &(push_told, &pushed_url, push_back, title_told, &retitled),
        )?;
        // In a key window AppKit gives a click to the view its hit test finds; this window is
        // never key, so its first click only activates it (as the spike found). Which view gets
        // a click on the page, and that view's `mouseDown:` as AppKit would send it.
        let clicked_by_window = events.iter().any(|e| e == "Clicked");
        let superview = unsafe { content.superview() };
        let in_frame = content.convertPoint_toView(over_page, superview.as_deref());
        let hit_view = content.hitTest(in_frame);
        let hit_is_page_view = hit_view.as_deref().is_some_and(|v| std::ptr::eq(v, web));
        let hit_class = hit_view.as_deref().map(class_name);
        let down = mouse_event(&ns_window, &content, NSEventType::LeftMouseDown, over_page)?;
        let up = mouse_event(&ns_window, &content, NSEventType::LeftMouseUp, over_page)?;
        let view: &NSResponder = web;
        view.mouseDown(&down);
        view.mouseUp(&up);
        let clicked_flag = self.web.clicked_at() == Some(second_place().center());
        ex.timer(LOAD_POLL).await;
        let mut clicked_told = false;
        while let Ok(event) = events_rx.try_recv() {
            clicked_told |= event == EngineEvent::Clicked;
        }
        check(
            hit_is_page_view && clicked_flag && clicked_told,
            "a click on the page is the page view's, and is told",
            &(&hit_class, clicked_flag, clicked_told),
        )?;
        self.web.settle_click();
        // The keyboard over to the page and back, as a browser tab hands it.
        let took = self.web.take_keyboard();
        let page_has_it = self.web.has_keyboard();
        let gave = self.web.give_keyboard_back();
        let gpui_has_it = first_responder_is(&ns_window, &gpui_view);
        check(
            took && page_has_it && gave && gpui_has_it,
            "the keyboard goes to the page and back",
            &(took, page_has_it, gave, gpui_has_it),
        )?;
        // ⌃Tab with the page holding the keyboard: AppKit's own route (the window's
        // `sendEvent:`), then the page view's `keyDown:` on its own. Neither types into the page.
        let field_before = within(
            self.web.page().eval(
                "document.getElementById('name').focus(), document.getElementById('name').value",
            ),
            ANSWER_LIMIT,
            &ex,
        )
        .await?;
        self.web.take_keyboard();
        let ctrl_tab = |kind| {
            key_event_of(
                &ns_window,
                kind,
                "\t",
                KEY_TAB,
                NSEventModifierFlags::Control,
            )
        };
        let before = self.actions.borrow().len();
        ns_window.sendEvent(&*ctrl_tab(NSEventType::KeyDown)?);
        ns_window.sendEvent(&*ctrl_tab(NSEventType::KeyUp)?);
        let by_window: Vec<&str> = self.actions.borrow()[before..].to_vec();
        let before = self.actions.borrow().len();
        let view: &NSResponder = web;
        view.keyDown(&*ctrl_tab(NSEventType::KeyDown)?);
        let by_page_view: Vec<&str> = self.actions.borrow()[before..].to_vec();
        ex.timer(RESEND_WAIT).await;
        let field_after = within(
            self.web
                .page()
                .eval("document.getElementById('name').value"),
            ANSWER_LIMIT,
            &ex,
        )
        .await?;
        check(
            by_page_view == ["ctrl-tab"] && field_after == field_before,
            "⌃Tab in the page reaches GPUI, not the page",
            &(&by_window, &by_page_view, &field_before, &field_after),
        )?;
        // 9. The browser keys (Task 4e): the page has the keyboard and its tab GPUI's focus.
        // ⌘[ goes back (from the pushState above) and ⌘R reloads, in the page, and neither
        // reaches fuxx (no previous pane, no rename); ⌘= zooms the page and ⌘0 sets it back;
        // fuxx's keys still reach fuxx.
        self.focused_context("BrowserTab", cx)?;
        self.web.take_keyboard();
        let back = self.key(&ns_window, "[", KEY_LEFT_BRACKET, &ex).await?;
        let deadline = Instant::now() + SETTLE_LIMIT;
        while self.web.page().state().url != home {
            check(
                Instant::now() < deadline,
                "⌘[ never went back",
                &(&back, self.web.page().state().url),
            )?;
            ex.timer(LOAD_POLL).await;
        }
        within(
            self.web.page().eval("window.fuxxMark = 7"),
            ANSWER_LIMIT,
            &ex,
        )
        .await?;
        let reload = self.key(&ns_window, "r", KEY_R, &ex).await?;
        let deadline = Instant::now() + SETTLE_LIMIT;
        let reloaded = loop {
            let mark = within(self.web.page().eval("window.fuxxMark"), ANSWER_LIMIT, &ex).await;
            if !self.web.page().state().loading && mark == Ok(Value::Null) {
                break true;
            }
            if Instant::now() >= deadline {
                break false;
            }
            ex.timer(LOAD_POLL).await;
        };
        let zoom_before = self.web.page().zoom();
        let zoom_in = self.key(&ns_window, "=", KEY_EQUAL, &ex).await?;
        let zoom_in_to = self.web.page().zoom();
        let actual_size = self.key(&ns_window, "0", KEY_0, &ex).await?;
        let actual_size_to = self.web.page().zoom();
        let mut fuxx_keys = serde_json::Map::new();
        for (name, chars, code) in [
            ("cmd-w", "w", KEY_W),
            ("cmd-t", "t", KEY_T),
            ("cmd-n", "n", KEY_N),
            ("cmd-1", "1", KEY_1),
        ] {
            fuxx_keys.insert(name.into(), self.key(&ns_window, chars, code, &ex).await?);
        }
        let only = |key: &Value, action: &str| {
            key["handled"] == json!(true)
                && key["gpui_actions_at_once"] == json!([action])
                && key["gpui_actions_later"] == json!([])
                && key["web_view_handled"] == json!(0)
        };
        let fuxx_reached = fuxx_keys.iter().all(|(name, key)| only(key, name));
        let page_keyboard_kept = self.web.has_keyboard();
        check(
            only(&back, "page back")
                && only(&reload, "page reload")
                && reloaded
                && only(&zoom_in, "page zoom in")
                && (zoom_before - 1.0).abs() < 1e-3
                && (zoom_in_to - 1.1).abs() < 1e-3
                && only(&actual_size, "page actual size")
                && (actual_size_to - 1.0).abs() < 1e-3
                && fuxx_reached
                && page_keyboard_kept,
            "browser keys act on the page; fuxx's keys reach fuxx",
            &(
                &back,
                &reload,
                reloaded,
                (zoom_before, zoom_in_to, actual_size_to),
                &fuxx_keys,
                page_keyboard_kept,
            ),
        )?;
        let browser_keys = json!({
            "cmd-[": back,
            "cmd-r": { "key": reload, "page_reloaded": reloaded },
            "cmd-=": { "key": zoom_in, "zoom": [zoom_before, zoom_in_to] },
            "cmd-0": { "key": actual_size, "zoom": actual_size_to },
            "fuxx_keys": fuxx_keys,
            "page_still_has_keyboard": page_keyboard_kept,
        });
        // A page holding the keyboard gives it back to GPUI's view before it hides.
        self.web.take_keyboard();
        self.web.hide();
        let hidden_gave_back = first_responder_is(&ns_window, &gpui_view) && web.isHidden();
        check(
            hidden_gave_back,
            "hiding gives the keyboard back first",
            &responder_name(&ns_window, web, &gpui_view),
        )?;
        // Pop Out: a second page, loaded, moved whole into a browser window.
        let other = PaneWebView::new(false, self.mtm);
        other.attach(&content, &gpui_view);
        other.route_events_to(&gpui_view);
        let second = format!("{home}two");
        other.page().load(&second);
        let deadline = Instant::now() + SETTLE_LIMIT;
        while other.page().state().loading || other.page().state().url != second {
            check(
                Instant::now() < deadline,
                "the second page never loaded",
                &second,
            )?;
            ex.timer(LOAD_POLL).await;
        }
        let marked = within(other.page().eval("window.fuxxMark = 42"), ANSWER_LIMIT, &ex).await?;
        let other_view: Retained<NSView> = Retained::from(other.view() as &NSView);
        let page = other.into_page();
        let left_window = other_view.window().is_none();
        let look = BarLook {
            dark: true,
            accent: Rgb {
                r: 137,
                g: 180,
                b: 250,
            },
            address_bar: true,
        };
        let popped = Browser::adopt(page, "probe", &look, self.mtm);
        let popped_url = popped.state().url;
        // The same page, not loaded again: what its script set is still there.
        let still_marked = within(popped.eval("window.fuxxMark"), ANSWER_LIMIT, &ex).await?;
        let in_browser_window = other_view
            .window()
            .is_some_and(|w| !std::ptr::eq(&*w, &*ns_window));
        check(
            marked == json!(42)
                && left_window
                && popped_url == second
                && still_marked == json!(42)
                && in_browser_window,
            "Pop Out moves the live page into a browser window",
            &(left_window, &popped_url, &still_marked, in_browser_window),
        )?;
        drop(popped);
        // 10. Picking a part of a page (Browser 1).
        let picker = || pick::Picker::over(&ns_window, &content, &gpui_view, self.mtm, &ex);
        let picking = pick::steps(picker()?, &home).await?;
        cx.update(|cx| {
            cx.set_global(NativeWindow {
                content: content.clone(),
                gpui: gpui_view.clone(),
            });
        });
        let cocoa = |_| {
            let hands = Cocoa::newest(ns_window.clone(), &gpui_view)?;
            Ok(Box::new(hands) as Box<dyn Hands>)
        };
        comments::steps(self.window, cocoa, &home, cx).await?;
        // 11. An agent's hands (Browser 2).
        let mut driven = picker()?;
        let driving = drive::steps(&mut driven, &home).await?;
        let cursor = cursor::steps(&mut driven, &home).await?;
        hold::steps(&mut driven, &home).await?;
        asks::steps(&mut driven, &home).await?;
        driven.web.remove();
        drop(driven);
        // A closed tab's page leaves the window at once (and stops), whoever still holds it.
        self.web.remove();
        let removed =
            web.window().is_none() && !content.subviews().iter().any(|v| std::ptr::eq(&*v, web));
        check(removed, "a closed tab's page leaves the window", &removed)?;

        Ok(json!({
            "view_order": order,
            "content_view_flipped": content.isFlipped(),
            "place": {
                "placeholder": bounds_json(placed),
                "content_height": f32::from(viewport.height),
                "web_frame": rect_json(frame),
                "gpui_scale": gpui_scale,
                "backing_scale": backing_scale,
                "web_backing_size": [backing.width, backing.height],
            },
            "bounds_change": {
                "placeholder": bounds_json(second_place()),
                "before_next_frame": rect_json(before_frame),
                "after_one_frame": rect_json(after_frame),
                "frames_to_follow": 1,
            },
            "window_resize": {
                "content_height": TALLER,
                "before_next_frame": rect_json(between),
                "after_one_frame": rect_json(after_resize),
            },
            "hide": {
                "overlay_point_hits_while_shown": covered,
                "hidden_under_overlay": hidden,
                "overlay_point_hits_while_hidden": uncovered,
                "shown_again": shown_again,
            },
            "over_the_page": over,
            "page": { "url": home, "title": title, "inner_size": page_size },
            "keys": {
                "gpui_view_first_responder": { "cmd-w": gpui_has_keys },
                "web_view_first_responder": page_has_keys,
                "main_menu_cmd_w": menu,
                "by_gpui_focus": gpui_focus,
                "typing_x": typing,
                "routed_through_gpui_first": routed,
                "page_still_has_keyboard": still_page,
                "gpui_view_accepts_first_responder": gpui_view.acceptsFirstResponder(),
                "web_view_accepts_first_responder": web.acceptsFirstResponder(),
            },
            "mouse": {
                "web_view_first_responder": page_keyboard_moves,
                "web_view_first_responder_routed": page_keyboard_moves_routed,
                "gpui_view_first_responder": gpui_keyboard_moves,
                "keyboard_after_click_beside_page": after_click_beside,
                "keyboard_after_click_on_page": after_click_on_page,
                "window_visible": ns_window.isVisible(),
                "window_key": ns_window.isKeyWindow(),
            },
            "browser_tab": {
                "navigation_told": navigation_told,
                "same_document": { "push_state_told": push_told, "url": pushed_url, "can_go_back": push_back, "late_title_told": title_told, "title": retitled },
                "click": {
                    "by_window_sendevent": clicked_by_window,
                    "hit_view": hit_class,
                    "hit_is_page_view": hit_is_page_view,
                    "page_view_mouse_down_told": clicked_told,
                    "clicked_flag": clicked_flag,
                },
                "keyboard": { "took": took, "page_had_it": page_has_it, "gave_back": gave, "gpui_has_it": gpui_has_it },
                "ctrl_tab": { "by_window": by_window, "by_page_view": by_page_view, "page_field_unchanged": field_after == field_before },
                "hide_gives_keyboard_back": hidden_gave_back,
                "pop_out": { "left_fuxx_window": left_window, "url_kept": popped_url == second, "page_state_kept": still_marked == json!(42), "in_browser_window": in_browser_window },
                "closed_page_removed": removed,
                "browser_keys": browser_keys,
            },
            "picking": picking,
            "driving": driving,
            "cursor": cursor,
            "ms": started.elapsed().as_millis() as u64,
        }))
    }
}
