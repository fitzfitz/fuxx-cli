//! The self-test's held page: one that an agent works in hears nothing of a person's clicks and keys, and still scrolls,
//! takes the agent's own acts, and is theirs again at once. Must not: say when a page is held (`Driver::hold` does).

use std::time::{Duration, Instant};

use gpui::{AsyncApp, Entity};
use objc2_app_kit::NSEventModifierFlags;
use serde_json::{Map, Value, json};

use fuxx_browser::drive::{self, Act, Cursor, Doing, Driver, Held, Script};
use fuxx_browser::pick::Said;
use fuxx_browser_ui::tab::BrowserTab;
use fuxx_ui::platform::web_answer::within;

use super::cursor::{KEY_A, cursor, middle_of};
use super::drive::{act, named, outline, run};
use super::events::check;
use super::pick::Picker;
use super::{ANSWER_LIMIT, LOAD_POLL};
use crate::browser_host::commands::provider_agent;
use crate::logos::{Logo, LogoArt};

/// Something told to who uses the page.
type Tells<'a> = &'a dyn Fn(&mut Driver, Instant);

/// Where the agent's cursor was on the page before.
pub(super) const AT: (i32, i32) = (200, 90);
/// Longer than the loader takes to be there (0.4 s, and 0.2 s to fade in).
const FADED_IN: Duration = Duration::from_millis(900);
/// Longer than a held page keeps to itself that it was pressed again (1.8 s).
const SAYS_SO_AGAIN: Duration = Duration::from_millis(2300);

pub(super) async fn steps(p: &mut Picker<'_>, home: &str) -> Result<(), String> {
    p.open(&format!("{home}drive")).await?;
    the_page_hears_only_the_agent(p).await?;
    the_words_stay_in_the_window(p).await?;
    super::cursor_stays::steps(p).await?;
    // Its own scripts and styles only, no pictures, Trusted Types, and another site's frame.
    p.open(&format!("{home}pick")).await?;
    a_strict_page_shows_it(p).await?;
    a_frame_has_a_shield(p).await?;
    nothing_of_it_is_in_a_picture(p).await
}

/// A whole browser tab: the page an agent's click led to is kept as the one before was, and is yours the moment it asks you
/// something, its turn ends or you take it over.
pub(super) async fn it_goes_along_to_a_new_page(
    p: &Picker<'_>,
    tab: &Entity<BrowserTab>,
    home: &str,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    const STEP: &str = "it_goes_along_to_a_new_page";
    const HELD: &str = "[location.pathname, document.querySelectorAll('[data-fuxx-hold]').length]";
    let claude = || provider_agent(1, "claude", true);
    let drive = |f: Tells<'_>| {
        cx.update(|cx| {
            tab.update(cx, |tab, cx| {
                tab.meet_agent(claude());
                tab.driver(|d| f(d, Instant::now()), cx);
            });
        });
    };
    let steps = |d: &mut Driver, now| d.step(claude().who, now);
    drive(&steps);
    soon(p, STEP, HELD, json!(["/pick", 1])).await?;
    p.eval("(window.was = 'here', 1)").await?;
    p.web.page().load(&format!("{home}two"));
    soon(p, STEP, HELD, json!(["/two", 1])).await?;
    drive(&|d, now| d.answered(1, now));
    soon(p, STEP, HELD, json!(["/two", 1])).await?;
    // Its cursor is there though it touched nothing on this page, and for as long as the page is its.
    const CURSOR: &str = "document.querySelectorAll('[data-fuxx-cursor]').length";
    soon(p, STEP, CURSOR, json!(1)).await?;
    let frees: [(Tells<'_>, u32); 3] = [
        (&|d, _| d.does(1, Doing::Asks), 1),
        (&|d, _| d.take(), 0),
        (
            &|d, now| {
                d.give(now);
                d.ended(1, now);
            },
            0,
        ),
    ];
    for (free, cursors) in frees {
        drive(free);
        soon(p, STEP, CURSOR, json!(cursors)).await?;
        soon(p, STEP, HELD, json!(["/two", 0])).await?;
        drive(&|d, now| {
            d.give(now);
            d.does(1, Doing::Works);
        });
        drive(&steps);
        soon(p, STEP, HELD, json!(["/two", 1])).await?;
    }
    drive(&|d, now| d.ended(1, now));
    soon(p, STEP, HELD, json!(["/two", 0])).await?;

    // WebKit has the page it left as it was, scripts and all; Chrome, as fuxx starts it, loads it again.
    const BACK: &str = "a_page_gone_back_to_is_free";
    p.eval("(history.back(), 1)").await?;
    soon(p, BACK, HELD, json!(["/pick", 0])).await?;
    let was = p.eval("window.was ?? null").await?;
    let lock = "return !!(globalThis.fuxxGuard && globalThis.fuxxGuard.lock);";
    let lock = run(p, script(lock)).await?;
    let same = p.web.clone().drawn().is_none();
    check(
        (was == json!("here")) == same && lock == json!(false),
        BACK,
        &(was, lock),
    )
}

pub(super) fn held(works: bool) -> Script {
    Held {
        mark: Logo::Antigravity.mark().unwrap_or_default(),
        name: "Antigravity".into(),
        works,
        moves: true,
        few: false,
    }
    .script(Some(AT))
}

pub(super) fn script(body: &str) -> Script {
    Script {
        body: body.into(),
        args: Map::new(),
    }
}

/// What `js` makes of the shadow root of fuxx's element called `name`: closed to the page, and kept by [`keep_roots`].
pub(super) async fn inside(p: &Picker<'_>, name: &str, js: &str) -> Result<Value, String> {
    let body = format!(
        "const root = globalThis.probeRoots.findLast((r) => r.host.isConnected && r.host.hasAttribute('{name}')); \
         if (!root) return null; const one = (s) => root.querySelector(s); return {js};"
    );
    run(p, script(&body)).await
}

/// From here on fuxx's own world keeps each closed root it makes, for [`inside`].
async fn keep_roots(p: &Picker<'_>) -> Result<(), String> {
    const KEEP: &str = "globalThis.probeRoots = []; const make = Element.prototype.attachShadow; \
        Element.prototype.attachShadow = function (how) { const root = make.call(this, how); \
        globalThis.probeRoots.push(root); return root; }; return true;";
    run(p, script(KEEP)).await.map(|_| ())
}

/// Waits for the loader to be there. The clock of a page that isn't on a screen stands still, as this run's is in WebKit:
/// what fades is then put at its end.
async fn faded_in(p: &Picker<'_>) -> Result<(), String> {
    p.ex.timer(FADED_IN).await;
    for name in ["data-fuxx-cursor", "data-fuxx-hold"] {
        let end = "root.getAnimations().forEach((a) => a.transitionProperty && a.finish())";
        inside(p, name, end).await?;
    }
    Ok(())
}

/// `js` is `wanted`, soon: a page's own process takes the mouse and the keys when it comes to them.
async fn soon(p: &Picker<'_>, step: &str, js: &str, wanted: Value) -> Result<(), String> {
    let deadline = Instant::now() + ANSWER_LIMIT;
    loop {
        let now = p.eval(js).await?;
        if now == wanted {
            return Ok(());
        }
        check(Instant::now() < deadline, step, &(js, &now, &wanted))?;
        p.ex.timer(LOAD_POLL).await;
    }
}

async fn the_page_hears_only_the_agent(p: &mut Picker<'_>) -> Result<(), String> {
    const STEP: &str = "the_page_hears_only_the_agent";
    const ROWS: &str = "document.querySelectorAll('#rows li').length";
    const TYPED: &str = "document.getElementById('name').value";
    let none = NSEventModifierFlags::empty();
    p.eval(
        "window.reached = []; for (const type of ['pointerdown', 'mousedown', 'mouseup', 'click', 'keydown', 'keyup', \
         'input']) addEventListener(type, (e) => { if (e.isTrusted) reached.push(type); }, true); \
         document.getElementById('name').focus(); 1",
    )
    .await?;
    p.web.take_keyboard();
    let page = outline(p).await?;
    let (x, y) = middle_of(p, "#add").await?;
    for works in [false, true] {
        run(p, held(works)).await?;
        p.quiet(STEP).await?;
        p.click(x, y, none)?;
        let said = p.says(STEP).await?;
        check(said == Said::Locked, STEP, &said)?;
        p.key("a", KEY_A, none)?;
        // It says so once for both.
        p.quiet(STEP).await?;
        let seen = p.eval(&format!("[{ROWS}, {TYPED}, reached]")).await?;
        check(seen == json!([0, "", []]), STEP, &(works, &seen))?;
        p.ex.timer(SAYS_SO_AGAIN).await;
    }

    // The agent's own acts come through.
    act(p, Act::Click(named(&page, "button", "Add a row")?)).await?;
    act(p, Act::Fill(named(&page, "textbox", "Name")?, "Ada".into())).await?;
    let lane = named(&page, "button", "Lane")?;
    for from in ["Card", "Handle"] {
        let from = named(&page, "button", from)?;
        let to = lane.clone();
        act(p, Act::Drag { from, to }).await?;
    }
    let seen = p
        .eval(&format!(
            "[{ROWS}, {TYPED}, seen.splice(0).filter((s) => /^(drop|moved)/.test(s))]"
        ))
        .await?;
    let wanted = json!([1, "Ada", ["drop card 7", "moved true to lane"]]);
    check(seen == wanted, STEP, &seen)?;

    p.eval("scrollTo(0, 0); 1").await?;
    p.hands.wheel((200.0, 150.0), 120.0)?;
    soon(p, "a_held_page_scrolls", "scrollY > 0", json!(true)).await?;
    p.eval("scrollTo(0, 0); 1").await?;

    run(p, script(drive::free_js())).await?;
    let (x, y) = middle_of(p, "#add").await?;
    p.click(x, y, none)?;
    soon(p, "a_page_is_free_at_once", ROWS, json!(2)).await?;
    let left = p
        .eval("document.querySelectorAll('[data-fuxx-hold]').length")
        .await?;
    check(left == json!(0), "a_page_is_free_at_once", &left)
}

async fn the_words_stay_in_the_window(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "the_words_stay_in_the_window";
    keep_roots(p).await?;
    // Made anew, in a root that is kept.
    run(p, script(drive::cursor_gone_js())).await?;
    p.eval(
        "for (const [name, at] of Object.entries({ A: 'left:0;top:0', B: 'right:0;top:0', C: 'left:0;bottom:0', \
         D: 'right:0;bottom:0' })) { const b = document.createElement('button'); b.textContent = 'Corner ' + name; \
         b.style.cssText = 'position:fixed;width:70px;height:24px;' + at; document.body.append(b); } 1",
    )
    .await?;
    let page = outline(p).await?;
    for corner in ["A", "B", "C", "D"] {
        let to = named(&page, "button", &format!("Corner {corner}"))?;
        let long = Cursor {
            why: Some("Opening the settings to see if the address is kept ".repeat(6)),
            // Measured where it goes, not on its way.
            moves: false,
            ..cursor()
        };
        run(p, long.to(Some(&to), false)).await?;
        let seen = inside(
            p,
            "data-fuxx-cursor",
            "(() => { const r = one('.why').getBoundingClientRect(); return { width: r.width, \
             lines: one('.words').getBoundingClientRect().height / 16, \
             inside: r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight }; })()",
        )
        .await?;
        check(
            seen == json!({ "width": 240, "lines": 3, "inside": true }),
            STEP,
            &(corner, &seen),
        )?;
    }
    run(p, script(drive::cursor_gone_js())).await.map(|_| ())
}

async fn a_strict_page_shows_it(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "a_strict_page_shows_it";
    keep_roots(p).await?;
    let save = named(&outline(p).await?, "button", "Save it")?;
    run(p, cursor().to(Some(&save), false)).await?;
    run(p, held(true)).await?;
    faded_in(p).await?;
    let drawn = "(() => { const svg = one('svg'); const r = svg.getBoundingClientRect(); \
        return [r.width, r.height, svg.querySelectorAll('path').length > 0]; })()";
    for name in ["data-fuxx-cursor", "data-fuxx-hold"] {
        let mark = inside(p, name, drawn).await?;
        check(mark == json!([16, 16, true]), STEP, &(name, &mark))?;
    }
    let seen = inside(
        p,
        "data-fuxx-hold",
        "[getComputedStyle(one('.dim')).opacity, getComputedStyle(one('.middle')).opacity, one('.says').textContent]",
    )
    .await?;
    let back = inside(
        p,
        "data-fuxx-cursor",
        "getComputedStyle(one('.body')).opacity",
    )
    .await?;
    check(
        seen == json!(["0.25", "1", "Antigravity is working…"]) && back == json!("0.35"),
        STEP,
        &(&seen, &back),
    )
}

/// A click in another site's frame is in a document of its own, where nothing of the page's hears it.
async fn a_frame_has_a_shield(p: &mut Picker<'_>) -> Result<(), String> {
    const STEP: &str = "a_frame_has_a_shield";
    const ON_TOP: &str = "document.elementFromPoint(310, 30).hasAttribute('data-fuxx-hold')";
    // Nor has it the keyboard, whoever gives it that.
    p.quiet(STEP).await?;
    p.web.take_keyboard();
    p.eval("(document.querySelector('iframe').focus(), 1)")
        .await?;
    soon(p, STEP, "document.activeElement.tagName", json!("BODY")).await?;
    p.key("a", KEY_A, NSEventModifierFlags::empty())?;
    let said = p.says(STEP).await?;
    check(said == Said::Locked, STEP, &said)?;
    p.ex.timer(SAYS_SO_AGAIN).await;
    check(p.eval(ON_TOP).await? == json!(true), STEP, &"no shield")?;
    p.click(310.0, 30.0, NSEventModifierFlags::empty())?;
    let said = p.says(STEP).await?;
    let focus = p.eval("document.activeElement.tagName").await?;
    check(
        said == Said::Locked && focus == json!("BODY"),
        STEP,
        &(&said, &focus),
    )?;
    let words = inside(p, "data-fuxx-hold", "one('.says').textContent").await?;
    check(
        words == json!("Locked. Take over to use the page"),
        STEP,
        &words,
    )?;
    run(p, script(drive::free_js())).await?;
    check(p.eval(ON_TOP).await? == json!(false), STEP, &"still there")
}

async fn nothing_of_it_is_in_a_picture(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "nothing_of_a_held_page_is_in_a_picture";
    let shot = || within(p.web.page().screenshot(None), ANSWER_LIMIT, p.ex);
    run(p, script(drive::cursor_gone_js())).await?;
    let before = shot().await?;
    run(p, held(true)).await?;
    faded_in(p).await?;
    let after = shot().await?;
    check(before == after, STEP, &(before.len(), after.len()))?;
    let shown = inside(p, "data-fuxx-hold", "getComputedStyle(root.host).opacity").await?;
    check(shown == json!("1"), STEP, &shown)?;
    run(p, script(drive::free_js())).await.map(|_| ())
}
