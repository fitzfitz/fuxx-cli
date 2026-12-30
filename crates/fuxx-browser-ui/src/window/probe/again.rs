//! The self-test's page on disk that is opened again (`Engine::show_again`). Must not: leave its files.

use super::*;

/// Chore 2026-12-30: the page at `url` in `dir`, changed on disk with its stylesheet each time, is shown again at the same
/// address, at another part of it, and with another query: each time the new page in its new style.
pub(super) async fn probe_page_again(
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
    // Another page's question, which nobody answers, doesn't hold it up; nor does its own.
    let mtm = MainThreadMarker::new().ok_or("not the main thread")?;
    let other = Browser::offscreen(mtm, false, &PROBE_LOOK);
    other.load(url);
    settle(&other, ex, |s| !s.loading && s.url == url).await?;
    for page in [&other, b] {
        drop(page.eval("setTimeout(() => alert('?'), 0)"));
    }
    ex.timer(Duration::from_millis(300)).await;
    let to = format!("{url}?v=3");
    b.show_again(&to);
    let came = settle(b, ex, |s| !s.loading && s.url == to).await;
    other.close();
    came?;
    // Going somewhere else right after: there it stays. Twice at once: the last one.
    b.show_again(&format!("{url}?v=4"));
    b.load(url);
    settle(b, ex, |s| !s.loading && s.url == url).await?;
    ex.timer(Duration::from_millis(500)).await;
    let stays = settle(b, ex, |s| !s.loading).await?;
    check(stays.url == url, "a page shown again gives way", &stays)?;
    let to = format!("{url}?v=5#part");
    b.show_again(&format!("{url}?v=5"));
    b.show_again(&to);
    settle(b, ex, |s| !s.loading && s.url == to).await?;
    b.load(url);
    settle(b, ex, |s| !s.loading && s.url == url).await?;
    Ok(())
}
