//! The hidden `fuxx __browser-probe` self-test: an off-screen `Browser` driven through every
//! operation, against pages it serves itself on 127.0.0.1; one JSON report line, then it quits.
//! `bar` drives the top bar, `engine` what the picker is built on, `server` serves the pages, `steps` is what every check uses.

use fuxx_ui::platform::png::png_size;
use fuxx_ui::platform::web_answer::{CLOSED, within};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{App, AsyncApp, BackgroundExecutor};
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_web_kit::WKWebsiteDataStore;
use serde_json::{Value, json};

use crate::webkit::page::answers::EVAL_REFUSED_HINT;
use crate::window::{BarLook, Browser, WINDOW_SIZE};
use fuxx_browser::drive::{self, Act, Ref, Script};
use fuxx_browser::scripts;

use bar::*;
use steps::*;

mod bar;
mod engine;
mod server;
mod steps;

pub use server::{serve_probe_pages, unused_port};

/// The bar the probe's other browsers have (the bar's own checks make theirs from themes).
const PROBE_LOOK: BarLook = BarLook {
    dark: true,
    accent: Rgb {
        r: 0x89,
        g: 0xb4,
        b: 0xfa,
    },
    address_bar: true,
};

/// The probe gives up and exits with code 2 after this long, whatever is still pending.
const PROBE_DEADLINE: Duration = Duration::from_secs(15);
/// The limit for the script that never returns.
const PROBE_HANG_LIMIT: Duration = Duration::from_secs(1);

/// `fuxx __browser-probe`: never returns. Exits 0 after printing a one-line JSON report of every
/// browser operation, 1 with a message on stderr if one misbehaves, 2 if it takes longer than
/// 15 s.
pub fn run_probe() -> ! {
    std::thread::spawn(|| {
        std::thread::sleep(PROBE_DEADLINE);
        eprintln!("fuxx __browser-probe: no answer in 15 s");
        std::process::exit(2);
    });
    gpui_platform::application().run(|cx: &mut App| {
        let mtm = MainThreadMarker::new().expect("GPUI runs its callback on the main thread");
        // GPUI made fuxx a regular app (a Dock icon); the probe shows nothing, so it isn't one.
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        cx.spawn(async move |cx: &mut AsyncApp| match probe(mtm, cx).await {
            Ok(report) => {
                println!("{report}");
                cx.update(|cx| cx.quit());
            }
            Err(message) => {
                eprintln!("fuxx __browser-probe: {message}");
                std::process::exit(1);
            }
        })
        .detach();
    });
    // The run loop only ends by exiting the process.
    std::process::exit(0)
}

/// Every operation through an off-screen `Browser`, each checked; the JSON report line.
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "the self-test's steps, in the order they must run"
)]
async fn probe(mtm: MainThreadMarker, cx: &mut AsyncApp) -> Result<String, String> {
    let started = Instant::now();
    let ex = cx.background_executor().clone();
    let base = format!("http://127.0.0.1:{}", serve_probe_pages()?);
    let home = format!("{base}/");
    let two = format!("{base}/two");
    // Keep-data off: the probe's pages leave nothing in the real, saved data store.
    let b = Browser::offscreen(mtm, false, &PROBE_LOOK);

    // The data stores. Off: every window shares the run's one in-memory store. On: the default
    // store, which keeps data on disk. Only looked at: the probe never deletes from it.
    let other = Browser::offscreen(mtm, false, &PROBE_LOOK);
    let kept = Browser::offscreen(mtm, true, &PROBE_LOOK);
    let (off_store, other_store, kept_store) = (store_of(&b), store_of(&other), store_of(&kept));
    // SAFETY: main thread (the marker); plain WebKit class method and property reads.
    let (default_store, off_persistent, on_persistent) = unsafe {
        (
            WKWebsiteDataStore::defaultDataStore(mtm),
            off_store.isPersistent(),
            kept_store.isPersistent(),
        )
    };
    let stores = json!({
        "off_persistent": off_persistent,
        "off_shared": std::ptr::eq(&*off_store, &*other_store),
        "off_is_default": std::ptr::eq(&*off_store, &*default_store),
        "on_persistent": on_persistent,
        "on_is_default": std::ptr::eq(&*kept_store, &*default_store),
    });
    check(
        stores["off_persistent"] == json!(false) && stores["off_is_default"] == json!(false),
        "keep-data off keeps nothing on disk",
        &stores,
    )?;
    check(
        stores["off_shared"] == json!(true),
        "keep-data off windows share one store",
        &stores,
    )?;
    check(
        stores["on_persistent"] == json!(true) && stores["on_is_default"] == json!(true),
        "keep-data on uses the default store",
        &stores,
    )?;
    other.close();
    kept.close();

    // The top bar.
    let bar = probe_bar(mtm, &ex, &base).await?;

    // A load that fails: nothing listens on that port.
    let dead = format!("http://127.0.0.1:{}/", unused_port()?);
    b.load(&dead);
    let loading_at_once = b.state().loading;
    let failed = settle(&b, &ex, |s| !s.loading).await?;
    check(
        failed.url.is_empty()
            && failed
                .error
                .as_ref()
                .is_some_and(|e| e.starts_with("the page failed to load: ")),
        "failed load",
        &failed,
    )?;

    // The test page.
    b.load(&home);
    let loaded = settle(&b, &ex, |s| !s.loading && s.url == home).await?;
    check(loaded.error.is_none(), "loaded page has no error", &loaded)?;
    check(loaded.title == "fuxx probe", "page title", &loaded)?;

    // A failed load while a page shows: WebKit's reason, the old page stays.
    b.load(&dead);
    let failed_over = settle(&b, &ex, |s| !s.loading).await?;
    check(
        failed_over.url == home
            && failed_over
                .error
                .as_ref()
                .is_some_and(|e| e.starts_with("the page failed to load: ")),
        "failed load over a page",
        &failed_over,
    )?;
    // A page the page itself asks for (a link click) clears that failure.
    let link = find_ref(&take_snapshot(&b, &ex).await?, "link", "page two")?;
    run(&b, &ex, &click(&link)).await?;
    let followed_link = settle(&b, &ex, |s| !s.loading && s.url == two).await?;
    check(
        followed_link.error.is_none(),
        "a page-initiated load clears the failure",
        &followed_link,
    )?;
    // An address NSURL can't read: nothing loads, the page stays, and that is the error.
    b.load("http://[");
    let invalid = settle(&b, &ex, |s| !s.loading).await?;
    check(
        invalid.url == two
            && invalid.error.as_deref() == Some("the page failed to load: not a valid address"),
        "an invalid address",
        &invalid,
    )?;
    b.load(&home);
    settle(&b, &ex, |s| !s.loading && s.url == home).await?;
    b.load(&home);
    let reloaded = settle(&b, &ex, |s| !s.loading && s.url == home).await?;
    check(
        reloaded.error.is_none(),
        "the same page loaded again",
        &reloaded,
    )?;

    // Any value comes back as JSON; a thrown exception is an error, not a timeout.
    let title = ask(&b, &ex, "document.title").await?;
    check(title == json!("fuxx probe"), "eval title", &title)?;
    let object = ask(
        &b,
        &ex,
        "({ n: 1, list: [true, null, 'x'], gone: undefined })",
    )
    .await?;
    check(
        object == json!({"n": 1, "list": [true, null, "x"]}),
        "eval object",
        &object,
    )?;
    let undefined = ask(&b, &ex, "undefined").await?;
    check(undefined == Value::Null, "eval undefined", &undefined)?;
    let statements = ask(&b, &ex, "const a = [1, 2, 3]; a.length").await?;
    check(statements == json!(3), "eval statements", &statements)?;
    let again = ask(&b, &ex, "const a = 'no clash'; a").await?;
    check(again == json!("no clash"), "eval statements again", &again)?;
    let element = ask(&b, &ex, "document.body").await?;
    let thrown = within(b.eval("throw new Error('boom')"), PROBE_ANSWER_LIMIT, &ex).await;
    check(
        thrown == Err("the script failed: Error: boom".into()),
        "thrown",
        &thrown,
    )?;
    let syntax = within(b.eval("1 +"), PROBE_ANSWER_LIMIT, &ex).await;
    check(
        syntax
            .as_ref()
            .is_err_and(|e| e.starts_with("the script failed: SyntaxError")),
        "syntax error",
        &syntax,
    )?;
    let lone = ask(&b, &ex, r"({ ['\udc00key']: '\ud800x' })").await?;
    check(
        lone == json!({"\u{FFFD}key": "\u{FFFD}x"}),
        "lone surrogates",
        &lone,
    )?;

    // Snapshot, fill, click, read, wait, press.
    let snapshot = take_snapshot(&b, &ex).await?;
    let outline_lines = scripts::render_outline(&snapshot).lines().count();
    let field = find_ref(&snapshot, "textbox", "your name")?;
    let go = find_ref(&snapshot, "button", "Go")?;
    let filled = run(&b, &ex, &drive::act(&Act::Fill(field, "probe".into()))).await?;
    check(filled == json!({"ok": true}), "fill", &filled)?;
    let clicked = run(&b, &ex, &click(&go)).await?;
    check(clicked == json!({"ok": true}), "click", &clicked)?;
    let heading = ask(&b, &ex, "document.getElementById('heading').textContent").await?;
    check(
        heading == json!("Hi, probe"),
        "heading after click",
        &heading,
    )?;
    let unknown = run(&b, &ex, &click(&"e999".parse()?)).await?;
    check(
        unknown == json!({"error": "unknown ref e999"}),
        "unknown ref",
        &unknown,
    )?;
    let read = run(&b, &ex, &drive::read()).await?;
    check(
        read.as_str().is_some_and(|t| t.contains("Hi, probe")),
        "read",
        &read,
    )?;
    let wait_hit = run(&b, &ex, &drive::shows(Some("Hi, probe"), Some("#go"))).await?;
    let wait_miss = run(&b, &ex, &drive::shows(Some("nowhere"), None)).await?;
    check(
        wait_hit == json!(true) && wait_miss == json!(false),
        "wait",
        &(&wait_hit, &wait_miss),
    )?;
    let not_a_key = run(&b, &ex, &drive::act(&Act::Press("constructor".into()))).await?;
    check(
        not_a_key["error"]
            .as_str()
            .is_some_and(|e| e.starts_with("unknown key \"constructor\"")),
        "press constructor",
        &not_a_key,
    )?;

    // `window.open` loads in the same window, and so does a `target="_blank"` link.
    let opened = ask(&b, &ex, "window.open('/two') === window").await?;
    check(
        opened == json!(true),
        "window.open answers the window",
        &opened,
    )?;
    settle(&b, &ex, |s| {
        !s.loading && s.url == two && s.title == "page two"
    })
    .await?;
    b.back();
    settle(&b, &ex, |s| !s.loading && s.url == home).await?;
    let blank_link = find_ref(
        &take_snapshot(&b, &ex).await?,
        "link",
        "page two in a new window",
    )?;
    let followed = run(&b, &ex, &click(&blank_link)).await?;
    check(
        followed == json!({"ok": true}),
        "click target=_blank",
        &followed,
    )?;
    let blank_target = settle(&b, &ex, |s| !s.loading && s.url == two).await?;
    b.back();
    let back = settle(&b, &ex, |s| !s.loading && s.url == home).await?;

    // Reload: a fresh page forgets what the old one set.
    ask(&b, &ex, "window.fuxxMark = 1").await?;
    b.reload();
    let deadline = Instant::now() + SETTLE_LIMIT;
    while ask(
        &b,
        &ex,
        "window.fuxxMark === undefined && document.readyState === 'complete'",
    )
    .await?
        != json!(true)
    {
        check(Instant::now() < deadline, "reload", &b.state())?;
        ex.timer(LOAD_POLL).await;
    }

    let engine = engine::probe_engine(&b, &ex).await?;

    // The screenshot: the whole view at the backing scale.
    let png = within(b.screenshot(None), PROBE_ANSWER_LIMIT, &ex).await?;
    let scale = b.window.backingScaleFactor();
    let size = png_size(&png);
    let expected = (
        (WINDOW_SIZE.width * scale) as u32,
        (WINDOW_SIZE.height * scale) as u32,
    );
    check(size == Some(expected), "screenshot size", &(size, scale))?;
    let dir = std::env::temp_dir().join("fuxx-browser-probe");
    let path: PathBuf = dir.join("screenshot.png");
    std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&path, &png))
        .map_err(|e| format!("couldn't save the screenshot to {}: {e}", path.display()))?;
    eprintln!(
        "[fuxx] browser probe: screenshot saved to {}",
        path.display()
    );

    // A page that breaks `JSON.stringify`: fuxx's own world has its own, so a click there runs once and is answered. In the
    // page's world the answer fails after the script ran, and it never runs again.
    b.load(&format!("{base}/patched"));
    settle(&b, &ex, |s| !s.loading && s.title == "clicks 0").await?;
    let count = find_ref(&take_snapshot(&b, &ex).await?, "button", "Count")?;
    let patched_run = run(&b, &ex, &click(&count)).await?;
    let after_run = settled_title(&b, &ex, "clicks 0").await?;
    let by_page = b.eval("document.querySelector('button').click()");
    let patched_eval = within(by_page, PROBE_ANSWER_LIMIT, &ex).await;
    let after_eval = settled_title(&b, &ex, &after_run).await?;
    check(
        patched_run == json!({"ok": true})
            && patched_eval.as_ref().is_err_and(|e| e.contains("patched"))
            && after_run == "clicks 1"
            && after_eval == "clicks 2",
        "each click runs once on a patched page",
        &(&patched_run, &after_run, &patched_eval, &after_eval),
    )?;

    // A page whose CSP allows no script: fuxx's scripts still run.
    b.load(&format!("{base}/locked"));
    settle(&b, &ex, |s| !s.loading && s.title == "locked").await?;
    let locked_title = ask(&b, &ex, "document.title;").await?;
    check(
        locked_title == json!("locked"),
        "eval under CSP",
        &locked_title,
    )?;
    let locked_snapshot = take_snapshot(&b, &ex).await?;
    let press = find_ref(&locked_snapshot, "button", "Press")?;
    let locked_click = run(&b, &ex, &click(&press)).await?;
    check(
        locked_click == json!({"ok": true}),
        "click under CSP",
        &locked_click,
    )?;
    let locked_iife = ask(&b, &ex, "(() => { const a = 2; return a * 21; })()").await?;
    check(locked_iife == json!(42), "an IIFE under CSP", &locked_iife)?;
    let locked_statements = within(b.eval("const a = 1; a"), PROBE_ANSWER_LIMIT, &ex).await;
    check(
        locked_statements.as_ref().is_err_and(|e| {
            e.starts_with("the script failed: EvalError")
                && e.ends_with(&format!("({EVAL_REFUSED_HINT})"))
        }),
        "statements under CSP",
        &locked_statements,
    )?;

    // The Edit menu's selectors reach the web view, and select all selects the page.
    let selectors = [sel!(cut:), sel!(copy:), sel!(paste:), sel!(selectAll:)];
    let missing: Vec<&str> = selectors
        .iter()
        .filter(|s| !b.page.view.respondsToSelector(**s))
        .map(|s| s.name().to_str().unwrap_or("?"))
        .collect();
    check(missing.is_empty(), "edit selectors", &missing)?;
    // SAFETY: main thread; `selectAll:` takes any sender.
    let _: () = unsafe { msg_send![&*b.page.view, selectAll: None::<&AnyObject>] };
    let selected = settle_value(&b, &ex, "String(getSelection())", |v| {
        v.as_str().is_some_and(|t| t.contains("Locked page"))
    })
    .await?;
    // ⌘Z and ⇧⌘Z end at the window, which takes `undo:` and `redo:` (not at the app).
    let undo = b.window.respondsToSelector(sel!(undo:)) && b.window.respondsToSelector(sel!(redo:));
    check(undo, "an undo responder", &undo)?;
    // The window's own ⌘W closes it; other shortcuts aren't the window's.
    let keyed = Browser::offscreen(mtm, false, &PROBE_LOOK);
    // With the keyboard in the page, WebKit takes every ⌘ key for the page first (and sends
    // back what the page leaves); the window alone is asked here.
    keyed.window.makeFirstResponder(None);
    let quit = keyed
        .window
        .performKeyEquivalent(&*command_key(&keyed.window, "q")?);
    check(!quit && !keyed.is_closed(), "⌘Q is not the window's", &quit)?;
    // ⌘= ⌘- ⌘0 are swallowed (the terminals' font size is not this window's), not passed on.
    let mut font_keys = vec![];
    for key in ["=", "-", "0"] {
        let swallowed = keyed
            .window
            .performKeyEquivalent(&*command_key(&keyed.window, key)?);
        check(
            swallowed && !keyed.is_closed(),
            "⌘= ⌘- ⌘0 are swallowed",
            &(key, swallowed),
        )?;
        font_keys.push(swallowed);
    }
    let closed_by_key = keyed
        .window
        .performKeyEquivalent(&*command_key(&keyed.window, "w")?);
    check(
        closed_by_key && keyed.is_closed(),
        "⌘W closes the window",
        &closed_by_key,
    )?;
    keyed.close();

    // Chore 35: a local page (file://) loads with the stylesheet and images beside it.
    let file_page = probe_file_page(&b, &ex).await?;

    // The title, and the user closing the window: noticed, and the browser still answers.
    b.set_title("probe — page two");
    let window_title = b.window.title().to_string();
    check(window_title == "probe — page two", "title", &window_title)?;
    check(!b.is_closed(), "open window is not closed", &())?;
    b.window.close();
    check(b.is_closed(), "user-closed window is closed", &())?;
    let after_close = ask(&b, &ex, "1 + 1").await?;

    // A script that never returns hits the caller's limit; closing answers what still waits.
    let hang = within(
        b.eval("(() => { while (true) {} })()"),
        PROBE_HANG_LIMIT,
        &ex,
    )
    .await;
    let hang_text = format!("the page didn't answer in {} s", PROBE_HANG_LIMIT.as_secs());
    check(hang == Err(hang_text), "timeout", &hang)?;
    let late_eval = b.eval("'late'");
    let late_screenshot = b.screenshot(None);
    b.close();
    let late_eval = late_eval.await.map_err(|_| "dropped".to_string())?;
    let late_screenshot = late_screenshot.await.map_err(|_| "dropped".to_string())?;
    check(
        late_eval == Err(CLOSED.into()) && late_screenshot == Err(CLOSED.into()),
        "closed mid-eval",
        &(&late_eval, &late_screenshot),
    )?;

    Ok(json!({
        "data_store": stores,
        "bar": bar,
        "failed_load": failed.error,
        "failed_load_over_a_page": { "url": failed_over.url, "error": failed_over.error },
        "error_after_a_link_click": followed_link.error,
        "invalid_address": invalid.error,
        "loading_right_after_load": loading_at_once,
        "page": { "url": loaded.url, "title": loaded.title },
        "eval": {
            "title": title,
            "object": object,
            "undefined": undefined,
            "statements": statements,
            "dom_node": element,
            "thrown": thrown.unwrap_err(),
            "syntax": syntax.unwrap_err(),
            "lone_surrogates": lone,
        },
        "snapshot": {
            "nodes": snapshot.nodes.len(),
            "refs": snapshot.nodes.iter().filter(|n| n.r#ref.is_some()).count(),
            "outline_lines": outline_lines,
        },
        "fill": filled,
        "click": clicked,
        "clicked": heading,
        "unknown_ref": unknown,
        "read_chars": read.as_str().map_or(0, |t| t.chars().count()),
        "wait": [wait_hit, wait_miss],
        "press_constructor": not_a_key,
        "window_open": opened,
        "target_blank": blank_target.url,
        "back": back.url,
        "reload": true,
        "engine": engine,
        "screenshot": { "bytes": png.len(), "size": size, "scale": scale },
        "patched_json": {
            "click": patched_run,
            "eval": patched_eval.unwrap_err(),
            "titles": [after_run, after_eval],
        },
        "csp_locked": {
            "eval": locked_title,
            "snapshot_nodes": locked_snapshot.nodes.len(),
            "click": locked_click,
            "iife": locked_iife,
            "statements": locked_statements.unwrap_err(),
        },
        "edit": { "selected": selected, "undo_responder": undo, "cmd_w_closes": closed_by_key, "cmd_q_passes": !quit, "font_keys_swallowed": font_keys },
        "file_page": file_page,
        "window_title": window_title,
        "user_closed": { "is_closed": true, "still_answers": after_close },
        "timeout": hang.unwrap_err(),
        "closed_mid_eval": [late_eval.unwrap_err(), late_screenshot.unwrap_err()],
        "ms": started.elapsed().as_millis() as u64,
    })
    .to_string())
}

fn click(r: &Ref) -> Script {
    drive::act(&Act::Click(r.clone()))
}

/// Chore 2026-12-30: the page at `url` in `dir`, changed on disk with its stylesheet each time, is shown again at the same
/// address, at another part of it, and with another query: each time the new page in its new style.
async fn probe_page_again(
    b: &Browser,
    ex: &BackgroundExecutor,
    dir: &std::path::Path,
    url: &str,
) -> Result<(), String> {
    for (n, after) in ["", "#part", "#part", "?v=2#part", ""]
        .into_iter()
        .enumerate()
    {
        let page = format!(
            "<!doctype html><title>local page</title><link rel=\"stylesheet\" href=\"style.css\"><h1 id=\"part\">{n}</h1>"
        );
        std::fs::write(dir.join("page.html"), page)
            .and_then(|()| {
                std::fs::write(
                    dir.join("style.css"),
                    format!("body {{ color: rgb({n}, 2, 3); }}"),
                )
            })
            .map_err(|e| format!("couldn't change the page: {e}"))?;
        let to = format!("{url}{after}");
        b.show_again(&to);
        let js =
            "[document.querySelector('h1').textContent, getComputedStyle(document.body).color]";
        let want = json!([n.to_string(), format!("rgb({n}, 2, 3)")]);
        let seen = settle_value(b, ex, js, |v| *v == want).await;
        check(
            seen == Ok(want),
            "a page shown again is read afresh",
            &(&to, &seen),
        )?;
        let state = settle(b, ex, |s| !s.loading && s.url == to).await?;
        check(state.error.is_none(), "a page shown again arrives", &state)?;
    }
    Ok(())
}

/// Chore 35: a page on disk (`file://`) with a stylesheet beside it and an image in a folder
/// under it: the page loads, its style applies, its image decodes. The page's report.
async fn probe_file_page(b: &Browser, ex: &BackgroundExecutor) -> Result<Value, String> {
    let dir = std::env::temp_dir().join(format!("fuxx-probe-file-{}", std::process::id()));
    let files = [
        (
            "page.html",
            "<!doctype html><html><head><meta charset=\"utf-8\"><title>local page</title>\
             <link rel=\"stylesheet\" href=\"style.css\"></head>\
             <body><h1>my-app mockup</h1><img src=\"img/dot.svg\"></body></html>",
        ),
        ("style.css", "body { color: rgb(1, 2, 3); }"),
        ("notes.txt", "my-app notes"),
        (
            "img/dot.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"7\" height=\"5\">\
             <rect width=\"7\" height=\"5\" fill=\"red\"/></svg>",
        ),
    ];
    for (name, text) in files {
        let path = dir.join(name);
        let made = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, text));
        made.map_err(|e| format!("couldn't write {}: {e}", path.display()))?;
    }
    let url = format!("file://{}", dir.join("page.html").display()).replace(' ', "%20");
    b.load(&url);
    let state = settle(b, ex, |s| !s.loading && s.url == url).await;
    let report = match state {
        Ok(state) => {
            let js = "[getComputedStyle(document.body).color, \
                      document.images[0] ? document.images[0].naturalWidth : -1]";
            let seen = settle_value(b, ex, js, |v| v[1].as_i64().is_some_and(|w| w > 0)).await;
            json!({ "title": state.title, "error": state.error, "seen": seen })
        }
        Err(e) => json!({ "error": e }),
    };
    check(
        report["title"] == "local page" && report["seen"]["Ok"] == json!(["rgb(1, 2, 3)", 7]),
        "a file:// page loads with its stylesheet and image",
        &report,
    )
    .inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&dir);
    })?;
    if let Err(e) = probe_page_again(b, ex, &dir, &url).await {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    // The review's finding: a script can't steer the page to another file (the policy).
    let notes = format!("file://{}", dir.join("notes.txt").display()).replace(' ', "%20");
    let _ = ask(b, ex, &format!("location.href = {}", json!(notes))).await;
    ex.timer(Duration::from_millis(500)).await;
    let stayed = settle(b, ex, |s| !s.loading).await;
    let _ = std::fs::remove_dir_all(&dir);
    let stayed = stayed?;
    check(
        stayed.url == url && stayed.title == "local page",
        "a local page can't go to a file that isn't a page",
        &stayed,
    )?;
    Ok(report)
}
