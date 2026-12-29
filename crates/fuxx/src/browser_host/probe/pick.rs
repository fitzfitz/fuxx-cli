//! The self-test's picking (Browser 1): a page's parts pointed at and boxed with real clicks, drags and keys, handed to
//! the window as AppKit would. Must not: call the picker's functions but to start and end it.

use std::rc::Rc;
use std::time::Instant;

use futures::channel::mpsc::{self, UnboundedReceiver};
use gpui::BackgroundExecutor;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSView, NSWindow};
use objc2_foundation::NSPoint;
use serde_json::{Value, json};

use fuxx_browser::dialog::Dialog;
use fuxx_browser::message;
use fuxx_browser::pick::{self, Colors, Look, PageRect, Picked, Said, Target};
use fuxx_browser_ui::engine::{Engine, EngineEvent, World};
use fuxx_browser_ui::tab::find_source;
use fuxx_browser_ui::webkit::PaneWebView;
use fuxx_ui::platform::web_answer::within;

use super::events::{check, key_event_of, mouse_event_with, rect};
use super::{ANSWER_LIMIT, LOAD_POLL, SETTLE_LIMIT};

pub(super) const KEY_ESCAPE: u16 = 0x35;
pub(super) const KEY_RETURN: u16 = 0x24;
/// How long the page may take to say something, and how long it has to stay silent to have said nothing.
const SAYS: std::time::Duration = std::time::Duration::from_secs(2);
const SILENT: std::time::Duration = std::time::Duration::from_millis(400);

/// The page over part of the window, and what it says.
pub(super) struct Picker<'a> {
    pub(super) window: &'a NSWindow,
    pub(super) web: Rc<PaneWebView>,
    pub(super) said: UnboundedReceiver<EngineEvent>,
    pub(super) ex: &'a BackgroundExecutor,
}

/// Every step on `home`'s `/pick`, each checked; what was seen.
pub(super) async fn steps(
    window: &NSWindow,
    content: &NSView,
    gpui: &NSView,
    home: &str,
    mtm: objc2::MainThreadMarker,
    ex: &BackgroundExecutor,
) -> Result<Value, String> {
    let mut p = Picker::over(window, content, gpui, mtm, ex);
    p.open(&format!("{home}pick")).await?;
    p.start().await?;
    let mut seen = serde_json::Map::new();

    // A click picks what is under it.
    p.click(70.0, 25.0, NSEventModifierFlags::empty())?;
    let save = p.element("click_picks_the_button").await?;
    check(
        save.selector == "[data-testid=\"save\"]"
            && (save.role.as_str(), save.name.as_str()) == ("button", "Save it")
            && at(save.rect) == [10, 10, 120, 30],
        "click_picks_the_button",
        &save,
    )?;
    seen.insert("click".into(), json!(save.selector));
    seen.insert("source".into(), json!(p.react_19_leads_to_a_file().await?));

    // With ⌥, what holds it.
    p.click(70.0, 25.0, NSEventModifierFlags::Option)?;
    let row = p.element("alt_click_picks_the_parent").await?;
    check(row.selector == "#row", "alt_click_picks_the_parent", &row)?;
    p.let_go().await?;

    // A control that can't be used, and another site's frame, are picked like any other.
    p.click(190.0, 25.0, NSEventModifierFlags::empty())?;
    let off = p.element("a_disabled_button_is_picked").await?;
    check(off.selector == "#off", "a_disabled_button_is_picked", &off)?;
    p.let_go().await?;
    p.click(310.0, 30.0, NSEventModifierFlags::empty())?;
    let frame = p.element("a_frame_is_picked_whole").await?;
    check(frame.tag == "iframe", "a_frame_is_picked_whole", &frame)?;
    p.let_go().await?;

    // A box round two cards.
    p.drag((5.0, 55.0), (185.0, 115.0))?;
    let (area, inside) = p.area("drag_picks_two_cards").await?;
    let texts: Vec<&str> = inside.iter().map(|e| e.text.as_str()).collect();
    check(
        texts == ["One", "Two"] && at(area) == [5, 55, 180, 60],
        "drag_picks_two_cards",
        &(area, &texts),
    )?;
    seen.insert("box".into(), json!(texts));
    p.let_go().await?;

    // A box on a picture: the picture says it all.
    p.drag((30.0, 140.0), (120.0, 180.0))?;
    let (_, inside) = p.area("drag_on_a_canvas_lists_nothing").await?;
    check(inside.is_empty(), "drag_on_a_canvas_lists_nothing", &inside)?;
    p.let_go().await?;

    // Nothing of a password or a token in what an agent would read.
    p.click(375.0, 185.0, NSEventModifierFlags::empty())?;
    let login = p.picked("password_and_token_are_hidden").await?;
    let text = message::text(&login);
    check(
        text.contains("#login")
            && text.contains("•••")
            && !text.contains("hunter2")
            && !text.contains("abcdef0123456789"),
        "password_and_token_are_hidden",
        &text,
    )?;

    // Ask is ⌘↵, or its button: the first of the bar under the pick.
    p.key("\r", KEY_RETURN, NSEventModifierFlags::Command)?;
    check(
        matches!(p.says("cmd_enter_asks").await?, Said::Ask(_)),
        "cmd_enter_asks",
        &(),
    )?;
    // Asked, it takes nothing more: the tab ends it once the picture is taken.
    p.click(70.0, 25.0, NSEventModifierFlags::empty())?;
    p.quiet("nothing_more_once_asked").await?;
    p.start().await?;
    p.click(70.0, 25.0, NSEventModifierFlags::empty())?;
    p.element("the_ask_button_asks").await?;
    p.click(30.0, 62.0, NSEventModifierFlags::empty())?;
    let asked = p.says("the_ask_button_asks").await?;
    check(matches!(asked, Said::Ask(_)), "the_ask_button_asks", &asked)?;
    p.start().await?;

    // What the page's own script makes up picks nothing.
    p.eval(
        "['pointermove', 'pointerdown', 'pointerup', 'mousedown', 'mouseup', 'click'].forEach((type) => \
         document.querySelector('.card').dispatchEvent(new PointerEvent(type, { bubbles: true, clientX: 30, \
         clientY: 70, isPrimary: true })))",
    )
    .await?;
    p.quiet("made_up_events_pick_nothing").await?;
    // It heard those (6, by a window's and a document's listener), and nothing of the person's.
    let heard = p.eval("window.heard").await?;
    check(heard == json!(12), "the_page_hears_nothing", &heard)?;

    // A modal dialog makes all outside it unusable: the picker goes in.
    p.eval("document.getElementById('ask').showModal()").await?;
    ex.timer(std::time::Duration::from_millis(300)).await;
    let yes = p
        .eval("(() => { const r = document.getElementById('yes').getBoundingClientRect(); return [r.x + 50, r.y + 15]; })()")
        .await?;
    let (x, y) = (yes[0].as_f64(), yes[1].as_f64());
    let (Some(x), Some(y)) = (x, y) else {
        return Err(format!("pick_over_a_modal: no place {yes}"));
    };
    p.click(x, y, NSEventModifierFlags::empty())?;
    let yes = p.element("pick_over_a_modal").await?;
    check(yes.selector == "#yes", "pick_over_a_modal", &yes)?;
    // Its buttons too (the bar is under the pick): outside the dialog they couldn't be pressed.
    p.click(x - 30.0, y + 39.0, NSEventModifierFlags::empty())?;
    let asked = p.says("ask_over_a_modal").await?;
    check(matches!(asked, Said::Ask(_)), "ask_over_a_modal", &asked)?;
    p.start().await?;
    p.click(x, y, NSEventModifierFlags::empty())?;
    p.element("escape_clears_then_leaves").await?;

    // Esc lets go of the pick, then ends the picking (and doesn't close the page's dialog).
    p.key("\u{1b}", KEY_ESCAPE, NSEventModifierFlags::empty())?;
    let first = p.says("escape_clears_then_leaves").await?;
    p.key("\u{1b}", KEY_ESCAPE, NSEventModifierFlags::empty())?;
    let second = p.says("escape_clears_then_leaves").await?;
    let open = p.eval("document.getElementById('ask').open").await?;
    check(
        (&first, &second) == (&Said::Cleared, &Said::Stopped) && open == json!(true),
        "escape_clears_then_leaves",
        &(first, second, open),
    )?;

    p.eval("document.getElementById('ask').close()").await?;
    p.over_a_components_dialog().await?;

    // Nothing of it is left, and the page has its mouse back.
    ex.timer(SILENT).await;
    let left = p
        .eval("[document.querySelectorAll('[data-fuxx-layer], [data-fuxx-pick]').length, window.heard]")
        .await?;
    p.click(230.0, 85.0, NSEventModifierFlags::empty())?;
    p.quiet("the_page_works_again_after").await?;
    let heard = p.eval("window.heard").await?;
    check(
        left == json!([0, 12]) && heard.as_u64().is_some_and(|n| n > 12),
        "the_page_works_again_after",
        &(&left, &heard),
    )?;

    // A page that goes ends it.
    p.start().await?;
    p.open(&format!("{home}two")).await?;
    let gone = p.says("a_new_page_ends_picking").await?;
    check(gone == Said::Stopped, "a_new_page_ends_picking", &gone)?;
    seen.insert("page_heard_after".into(), heard);
    p.web.remove();
    Ok(Value::Object(seen))
}

impl<'a> Picker<'a> {
    /// A page of its own over part of `window`.
    pub(super) fn over(
        window: &'a NSWindow,
        content: &NSView,
        gpui: &NSView,
        mtm: objc2::MainThreadMarker,
        ex: &'a BackgroundExecutor,
    ) -> Self {
        let web = PaneWebView::new(false, mtm);
        web.attach(content, gpui);
        web.route_events_to(gpui);
        let (events, said) = mpsc::unbounded();
        web.listen(events);
        web.view().setFrame(rect(100.0, 100.0, 400.0, 300.0));
        web.view().setHidden(false);
        Picker {
            window,
            web: Rc::new(web),
            said,
            ex,
        }
    }

    pub(super) async fn open(&mut self, url: &str) -> Result<(), String> {
        self.web.page().load(url);
        let deadline = Instant::now() + SETTLE_LIMIT;
        loop {
            let state = self.web.page().state();
            if !state.loading && state.url == url {
                return Ok(());
            }
            check(
                Instant::now() < deadline,
                "the page never loaded",
                &state.url,
            )?;
            self.ex.timer(LOAD_POLL).await;
        }
    }

    /// What the page asks, once it does.
    pub(super) async fn asks(&self, step: &str) -> Result<Dialog, String> {
        let deadline = Instant::now() + SAYS;
        loop {
            if let Some(dialog) = self.web.page().dialog() {
                return Ok(dialog);
            }
            check(Instant::now() < deadline, step, &"nothing asked")?;
            self.ex.timer(LOAD_POLL).await;
        }
    }

    async fn start(&self) -> Result<(), String> {
        let color = |s: &str| s.to_string();
        let look = Look {
            ask: "Ask claude ⌘↵".into(),
            agents: vec![(7, "claude-1".into()), (9, "agy-1".into())],
            to: Some(7),
            colors: Colors {
                accent: color("137, 180, 250"),
                on_accent: color("17, 17, 27"),
                panel: color("30, 30, 46"),
                hover: color("49, 50, 68"),
                border: color("69, 71, 90"),
                text: color("205, 214, 244"),
                dim: color("166, 173, 200"),
            },
        };
        let page = self.web.page();
        let started = page.call(World::Fuxx, &pick::start_js(), &look.args());
        within(started, ANSWER_LIMIT, self.ex).await?;
        self.web.take_keyboard();
        Ok(())
    }

    /// What the picked button's framework noted, its script and that one's map lead to the file it is written in, on a
    /// page whose own scripts may fetch nothing.
    async fn react_19_leads_to_a_file(&self) -> Result<String, String> {
        const STEP: &str = "react_19_leads_to_a_file";
        let root = std::env::temp_dir().join(format!("fuxx-pick-probe-{}", std::process::id()));
        let card = root.join("src/Card.tsx");
        let made =
            std::fs::create_dir_all(root.join("src")).and_then(|()| std::fs::write(&card, ""));
        made.map_err(|e| format!("{STEP}: {e}"))?;
        let page = self.web.page();
        let call = |world, body: &str, args: &_| Some(page.call(world, body, args));
        let found = find_source(call, Some(root.clone()), self.ex).await;
        let _ = std::fs::remove_dir_all(&root);
        let source = found.into_iter().next().flatten();
        let short = source.as_ref().map(|s| s.short());
        let component = source.as_ref().and_then(|s| s.component.as_deref());
        let file = source.as_ref().and_then(|s| s.file.as_deref());
        check(
            component == Some("SignIn")
                && file.is_some_and(|f| f.ends_with("src/Card.tsx"))
                && source.as_ref().and_then(|s| s.line) == Some(8),
            STEP,
            &source,
        )?;
        Ok(short.map(|s| s.to_string()).unwrap_or_default())
    }

    /// A component's dialog, in a shadow root of its own: the component is picked, and the picker's buttons can be pressed.
    async fn over_a_components_dialog(&mut self) -> Result<(), String> {
        const STEP: &str = "pick_over_a_component_s_dialog";
        self.eval(
            "(() => { const far = document.createElement('my-far'); document.body.append(far); \
             const root = far.attachShadow({ mode: 'open' }); const dialog = document.createElement('dialog'); \
             const yes = document.createElement('button'); yes.textContent = 'Far'; yes.style.width = '100px'; \
             yes.style.height = '30px'; dialog.append(yes); root.append(dialog); dialog.showModal(); })()",
        )
        .await?;
        self.start().await?;
        let at = self
            .eval(
                "(() => { const r = document.querySelector('my-far').shadowRoot.querySelector('button') \
                 .getBoundingClientRect(); return [r.x + 50, r.y + 15]; })()",
            )
            .await?;
        let number = |v: &Value| v.as_f64().unwrap_or_default();
        self.click(
            number(&at[0]),
            number(&at[1]),
            NSEventModifierFlags::empty(),
        )?;
        let far = self.element(STEP).await?;
        check(far.tag == "my-far", STEP, &far)?;
        let web = self.web.clone();
        let page = web.page();
        let body = "return globalThis.fuxxLayer.state();";
        let state = page.call(World::Fuxx, body, &serde_json::Map::new());
        let state = within(state, ANSWER_LIMIT, self.ex).await?;
        let ask = &state["buttons"]["Ask claude ⌘↵"];
        check(ask.is_array(), STEP, &state)?;
        self.click(
            number(&ask[0]),
            number(&ask[1]),
            NSEventModifierFlags::empty(),
        )?;
        let asked = self.says(STEP).await?;
        check(matches!(asked, Said::Ask(_)), STEP, &asked)?;
        let ended = page.call(World::Fuxx, pick::stop_js(), &serde_json::Map::new());
        within(ended, ANSWER_LIMIT, self.ex).await?;
        self.eval("document.querySelector('my-far').remove()")
            .await?;
        Ok(())
    }

    pub(super) async fn eval(&self, js: &str) -> Result<Value, String> {
        within(self.web.page().eval(js), ANSWER_LIMIT, self.ex).await
    }

    /// `x`, `y` of the page as a place in the window.
    fn place(&self, x: f64, y: f64) -> NSPoint {
        let view = self.web.view();
        let y = if view.isFlipped() {
            y
        } else {
            view.bounds().size.height - y
        };
        view.convertPoint_toView(NSPoint::new(x, y), None)
    }

    fn mouse(
        &self,
        kind: NSEventType,
        (x, y): (f64, f64),
        flags: NSEventModifierFlags,
    ) -> Result<(), String> {
        let event = mouse_event_with(self.window, kind, self.place(x, y), flags)?;
        // A move goes to who has the keyboard, and a window that isn't key passes none on.
        let view: &NSView = self.web.view();
        let hear: &NSEvent = &event;
        match kind {
            NSEventType::MouseMoved => view.mouseMoved(hear),
            NSEventType::LeftMouseDown => view.mouseDown(hear),
            NSEventType::LeftMouseDragged => view.mouseDragged(hear),
            _ => view.mouseUp(hear),
        }
        Ok(())
    }

    pub(super) fn click(&self, x: f64, y: f64, flags: NSEventModifierFlags) -> Result<(), String> {
        for kind in [
            NSEventType::MouseMoved,
            NSEventType::LeftMouseDown,
            NSEventType::LeftMouseUp,
        ] {
            self.mouse(kind, (x, y), flags)?;
        }
        Ok(())
    }

    fn drag(&self, from: (f64, f64), to: (f64, f64)) -> Result<(), String> {
        let none = NSEventModifierFlags::empty();
        let middle = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        self.mouse(NSEventType::MouseMoved, from, none)?;
        self.mouse(NSEventType::LeftMouseDown, from, none)?;
        self.mouse(NSEventType::LeftMouseDragged, middle, none)?;
        self.mouse(NSEventType::LeftMouseDragged, to, none)?;
        self.mouse(NSEventType::LeftMouseUp, to, none)
    }

    pub(super) fn key(
        &self,
        chars: &str,
        code: u16,
        flags: NSEventModifierFlags,
    ) -> Result<(), String> {
        let view: &NSView = self.web.view();
        let down = key_event_of(self.window, NSEventType::KeyDown, chars, code, flags)?;
        // As AppKit: a shortcut is offered as one first.
        if !flags.contains(NSEventModifierFlags::Command)
            || !self.window.performKeyEquivalent(&down)
        {
            view.keyDown(&down);
        }
        view.keyUp(&*key_event_of(
            self.window,
            NSEventType::KeyUp,
            chars,
            code,
            flags,
        )?);
        Ok(())
    }

    /// The next thing the picker says, `step` waiting for it.
    async fn says(&mut self, step: &str) -> Result<Said, String> {
        let deadline = Instant::now() + SAYS;
        loop {
            match self.said.try_recv() {
                Ok(EngineEvent::Said(value)) => {
                    return pick::parse(&value).ok_or_else(|| format!("{step}: said {value}"));
                }
                Ok(_) => {}
                Err(_) => {
                    check(Instant::now() < deadline, step, &"nothing said")?;
                    self.ex.timer(std::time::Duration::from_millis(10)).await;
                }
            }
        }
    }

    /// Nothing is said for a while.
    async fn quiet(&mut self, step: &str) -> Result<(), String> {
        self.ex.timer(SILENT).await;
        while let Ok(event) = self.said.try_recv() {
            check(!matches!(event, EngineEvent::Said(_)), step, &event)?;
        }
        Ok(())
    }

    /// Esc: the pick is let go of, and its buttons no longer lie over what comes next.
    async fn let_go(&mut self) -> Result<(), String> {
        self.key("\u{1b}", KEY_ESCAPE, NSEventModifierFlags::empty())?;
        let said = self.says("letting go").await?;
        check(said == Said::Cleared, "letting go", &said)
    }

    async fn picked(&mut self, step: &str) -> Result<Picked, String> {
        match self.says(step).await? {
            Said::Selected(picked) => Ok(picked),
            other => Err(format!("{step}: said {other:?}")),
        }
    }

    async fn element(&mut self, step: &str) -> Result<pick::Element, String> {
        match self.picked(step).await?.target {
            Target::Element(element) => Ok(*element),
            other => Err(format!("{step}: picked {other:?}")),
        }
    }

    async fn area(&mut self, step: &str) -> Result<(PageRect, Vec<pick::Element>), String> {
        match self.picked(step).await?.target {
            Target::Area { rect, inside } => Ok((rect, inside)),
            other => Err(format!("{step}: picked {other:?}")),
        }
    }
}

/// `rect` in whole pixels.
fn at(rect: PageRect) -> [i64; 4] {
    [rect.x, rect.y, rect.width, rect.height].map(|n| n.round() as i64)
}
