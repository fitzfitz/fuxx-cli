//! What the picker is built on (Browser 1), against real WebKit: an async call in fuxx's world and in the page's, a
//! message from fuxx's world that the page can't send, and a picture of a part of the page.

use std::time::Duration;

use futures::channel::mpsc;
use gpui::BackgroundExecutor;
use serde_json::{Map, Value, json};

use fuxx_browser::pick::PageRect;
use fuxx_ui::platform::png::png_size;
use fuxx_ui::platform::web_answer::within;

use super::steps::*;
use crate::engine::{Engine, EngineEvent, World};
use crate::window::Browser;

/// `body` with `args` in `world`, within the probe's limit.
async fn call(
    b: &Browser,
    ex: &BackgroundExecutor,
    world: World,
    body: &str,
    args: Value,
) -> Result<Value, String> {
    let args: Map<String, Value> = args.as_object().cloned().unwrap_or_default();
    within(b.page.call(world, body, &args), PROBE_ANSWER_LIMIT, ex).await
}

pub(super) async fn probe_engine(b: &Browser, ex: &BackgroundExecutor) -> Result<Value, String> {
    // A promise is waited for, and an argument arrives as it was, whatever is in it.
    let hostile = "\"); alert(1); (\"\u{2028}</script>";
    let body = "await new Promise((r) => setTimeout(r, 20)); return { n: n + 1, text };";
    let args = json!({ "n": 1, "text": hostile });
    let waited = call(b, ex, World::Fuxx, body, args).await?;
    check(
        waited == json!({ "n": 2, "text": hostile }),
        "an async call",
        &waited,
    )?;
    let nothing = call(b, ex, World::Fuxx, "", json!({})).await?;
    check(
        nothing == Value::Null,
        "a call that returns nothing",
        &nothing,
    )?;
    let refused = "await Promise.reject(new Error('no map'))";
    let refused = call(b, ex, World::Fuxx, refused, json!({})).await;
    check(
        refused == Err("the script failed: Error: no map".into()),
        "a rejected promise",
        &refused,
    )?;

    // The two worlds share the page and nothing else.
    call(b, ex, World::Fuxx, "window.fuxxSecret = 1", json!({})).await?;
    let seen = "return typeof window.fuxxSecret + ' ' + document.title";
    let seen = call(b, ex, World::Page, seen, json!({})).await?;
    check(
        seen == json!("undefined fuxx probe"),
        "the page can't see fuxx's variables",
        &seen,
    )?;

    // fuxx's world can say something; the page has no one to say it to.
    let (tx, mut said) = mpsc::unbounded();
    b.page.set_events(Some(tx));
    let say = "webkit.messageHandlers.fuxx.postMessage(JSON.stringify({ said: 'hello' }))";
    call(b, ex, World::Fuxx, say, json!({})).await?;
    let page = "return Boolean(window.webkit && webkit.messageHandlers \
                && webkit.messageHandlers.fuxx)";
    let page = call(b, ex, World::Page, page, json!({})).await?;
    check(page == json!(false), "the page has no channel", &page)?;
    ex.timer(Duration::from_millis(100)).await;
    b.page.set_events(None);
    let mut heard = vec![];
    while let Ok(event) = said.try_recv() {
        if let EngineEvent::Said(value) = event {
            heard.push(value);
        }
    }
    check(
        heard == [json!({ "said": "hello" })],
        "fuxx's world is heard",
        &heard,
    )?;

    // A part of the page, at the backing scale, zoomed or not; what runs off the edge is left out.
    let scale = b.window.backingScaleFactor();
    let mut sizes = vec![];
    for (zoom, rect, points) in [
        (1.0, (0.0, 0.0, 100.0, 50.0), (100.0, 50.0)),
        (1.5, (0.0, 0.0, 100.0, 50.0), (150.0, 75.0)),
        (1.0, (-20.0, -10.0, 100.0, 50.0), (80.0, 40.0)),
    ] {
        b.page.set_zoom(zoom);
        let (x, y, width, height) = rect;
        let rect = PageRect {
            x,
            y,
            width,
            height,
        };
        let png = within(b.page.screenshot(Some(rect)), PROBE_ANSWER_LIMIT, ex).await?;
        let expected = ((points.0 * scale) as u32, (points.1 * scale) as u32);
        let size = png_size(&png);
        check(size == Some(expected), "a part's size", &(zoom, rect, size))?;
        sizes.push(expected);
    }
    b.page.set_zoom(1.0);
    let off = PageRect {
        x: -300.0,
        y: 0.0,
        width: 100.0,
        height: 50.0,
    };
    let off = within(b.page.screenshot(Some(off)), PROBE_ANSWER_LIMIT, ex).await;
    check(
        off == Err("that part of the page isn't on screen".into()),
        "a part off the screen",
        &off.as_ref().map(Vec::len),
    )?;
    Ok(json!({ "call": waited, "refused": refused.unwrap_err(), "said": heard, "parts": sizes }))
}
