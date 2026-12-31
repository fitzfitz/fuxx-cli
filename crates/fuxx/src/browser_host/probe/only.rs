//! What only Chromium can do, on a real one (Browser 3): a request in full, and a Playwright test in a page that is watched,
//! by the Playwright `npx` has. Must not: go through a tab; `drawn` does.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use futures::StreamExt;
use objc2::MainThreadMarker;
use serde_json::{Value, json};

use fuxx_base::proc::{self, Ran};
use fuxx_browser_ui::chromium::{Chromium, ChromiumPage, Guest};
use fuxx_browser_ui::engine::Engine;
use fuxx_ui::platform::web_answer::within;

use super::events::check;
use super::pick::Picker;
use super::{ANSWER_LIMIT, LOAD_POLL, SETTLE_LIMIT};

pub(super) async fn a_request_in_full(p: &mut Picker<'_>, home: &str) -> Result<(), String> {
    const STEP: &str = "a_request_in_full";
    p.open(home).await?;
    let (seen, _) = p.web.page().requests(0).ok_or("no list of requests")?;
    p.eval(
        "document.cookie = 'login=ada'; fetch('/src/Card.tsx?token=abcdef0123456789', { method: 'POST', \
         headers: { Authorization: 'Bearer abcdef0123456789', 'Content-Type': 'application/json' }, \
         body: JSON.stringify({ name: 'Ada', password: 'hunter2' }) }).then((r) => r.text()).then(() => 1)",
    )
    .await?;
    let deadline = Instant::now() + ANSWER_LIMIT;
    let number = loop {
        let (_, new) = p.web.page().requests(seen).unwrap_or_default();
        let done = new.iter().find(|r| r.method == "POST" && r.ms.is_some());
        if let Some(n) = done.and_then(|r| r.n) {
            break n;
        }
        check(Instant::now() < deadline, STEP, &new)?;
        p.ex.timer(LOAD_POLL).await;
    };
    let full = within(p.web.page().request(number), ANSWER_LIMIT, p.ex).await?;
    let text = full.to_string();
    let secret = ["hunter2", "abcdef0123456789", "login=ada"];
    check(
        !secret.iter().any(|s| text.contains(s))
            && ["authorization", "cookie", "Ada", "sourceMappingURL"]
                .iter()
                .all(|s| text.contains(s)),
        STEP,
        &full,
    )?;
    let none = within(p.web.page().request(9999), ANSWER_LIMIT, p.ex).await;
    check(
        none.as_ref()
            .is_err_and(|e| e.starts_with("no request 9999")),
        STEP,
        &none,
    )
}

/// Clicks in the page fuxx has open, then opens one of its own, and leaves it there for a while.
const TEST: &str = "
const path = require('path');
const bin = process.env.PATH.split(path.delimiter).find((p) => p.includes('_npx'));
const { chromium } = require(path.join(bin, '..', 'playwright-core'));
const [address, home] = process.argv.slice(1);
(async () => {
  const browser = await chromium.connectOverCDP(address);
  const open = browser.contexts().flatMap((c) => c.pages());
  const page = open.find((p) => p.url() === home);
  await page.getByPlaceholder('your name').fill('Ada');
  await page.getByRole('button', { name: 'Go' }).click();
  await page.getByText('Hi, Ada').waitFor();
  const context = await browser.newContext();
  const own = await context.newPage();
  await own.goto(home + 'two');
  await own.waitForTimeout(700);
  const [popup] = await Promise.all([own.waitForEvent('popup'), own.evaluate(() => { window.open('/', '_blank'); })]);
  await popup.waitForLoadState();
  await own.waitForTimeout(700);
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
";

/// What the test did, or why there was none.
pub(super) async fn a_test_in_a_watched_tab(
    p: &mut Picker<'_>,
    chromium: &Chromium,
    home: &str,
    mtm: MainThreadMarker,
) -> Result<Value, String> {
    const STEP: &str = "a_test_in_a_watched_tab";
    let path = std::env::var_os("PATH").unwrap_or_default();
    let Some(npx) = std::env::split_paths(&path)
        .map(|dir| dir.join("npx"))
        .find(|npx| Path::is_file(npx))
    else {
        return Ok(json!("skipped: no npx"));
    };
    p.open(home).await?;
    let page = p.web.clone().drawn().ok_or("no Chromium page")?;
    let mut guests = chromium
        .guests()
        .ok_or("somebody hears of guests already")?;
    let address = within(page.door(), ANSWER_LIMIT, p.ex).await?;
    check(address.starts_with("ws://127.0.0.1:"), STEP, &address)?;
    // Asked again, it is the same door.
    let again = within(page.door(), ANSWER_LIMIT, p.ex).await?;
    check(again == address, STEP, &again)?;

    let mut test = Command::new(npx);
    test.args(["--yes", "-p", "playwright-core", "node", "-e", TEST])
        .args([&address, home]);
    let ran = p
        .ex
        .spawn(async move { proc::run_capped_streams(test, None, Duration::from_secs(20), true) });
    let own = a_page_a_test_opens(&mut guests, chromium, home, mtm, p).await;
    let ran = match ran.await {
        Ran::Exited(Some(0), _) => Ok(()),
        Ran::Exited(_, (_, said)) => Err(String::from_utf8_lossy(&said).into_owned()),
        Ran::TimedOut => Err("it took too long".to_string()),
        Ran::Failed => Err("it couldn't be started".to_string()),
    };
    let own = own.map_err(|why| format!("{why}; the test: {ran:?}"))?;
    let heading = p
        .eval("document.getElementById('heading').textContent")
        .await?;
    check(
        heading == json!("Hi, Ada") && ran.is_ok(),
        STEP,
        &(&heading, &ran),
    )?;
    Ok(json!(own))
}

async fn a_page_a_test_opens(
    guests: &mut futures::channel::mpsc::UnboundedReceiver<Guest>,
    chromium: &Chromium,
    home: &str,
    mtm: MainThreadMarker,
    p: &Picker<'_>,
) -> Result<String, String> {
    const STEP: &str = "a_page_a_test_opens";
    let timer = || p.ex.timer(Duration::from_secs(15));
    let next = futures::future::select(guests.next(), timer()).await;
    let futures::future::Either::Left((Some(Guest::Came(target)), _)) = next else {
        return Err(format!("{STEP}: no page came"));
    };
    let guest = ChromiumPage::of_guest(chromium.clone(), &target, mtm);
    let guest = guest.ok_or(format!("{STEP}: it is gone already"))?;
    let two = format!("{home}two");
    let deadline = Instant::now() + SETTLE_LIMIT;
    while guest.state().url != two || guest.state().title != "page two" {
        check(Instant::now() < deadline, STEP, &guest.state())?;
        p.ex.timer(LOAD_POLL).await;
    }
    // As the test has it, and only the test changes that.
    let wide = within(guest.eval("innerWidth"), ANSWER_LIMIT, p.ex).await?;
    check(wide == json!(1280), STEP, &wide)?;
    let device = within(guest.device("phone".parse().ok()), ANSWER_LIMIT, p.ex).await;
    check(device.is_err(), STEP, &device)?;
    let shot = within(guest.screenshot(None), ANSWER_LIMIT, p.ex).await?;
    check(shot.len() > 1000, STEP, &shot.len())?;
    // A window it opens is one more, and the page that opened it stays where it was; then both go.
    let mut told = vec![];
    while told.len() < 3 {
        match futures::future::select(guests.next(), timer()).await {
            futures::future::Either::Left((Some(guest), _)) => told.push(guest),
            _ => return Err(format!("{STEP}: only {told:?}")),
        }
        if told.len() == 1 {
            check(guest.state().url == two, STEP, &guest.state())?;
        }
    }
    let Guest::Came(popup) = told[0].clone() else {
        return Err(format!("{STEP}: {told:?}"));
    };
    let went = |id: &String| told[1..].contains(&Guest::Went(id.clone()));
    check(went(&popup) && went(&target), STEP, &told)?;
    guest.went();
    Ok("a test clicked, and its page was watched".to_string())
}
