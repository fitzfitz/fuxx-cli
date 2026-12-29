//! The self-test's questions (Browser 2): a page that asks in the middle of an agent's step, and one that goes while it asks.
//! Must not: answer but by the page's own engine.

use std::time::{Duration, Instant};

use serde_json::json;

use fuxx_browser::dialog::{Asks, Reply};
use fuxx_browser::drive::{self, Act, Cursor};
use fuxx_browser_ui::engine::Engine;
use fuxx_browser_ui::steps::Steps;

use super::drive::{Driven, named, outline};
use super::events::check;
use super::pick::Picker;

/// How soon an agent hears that the page asks.
const SOON: Duration = Duration::from_secs(1);

pub(super) async fn steps(p: &mut Picker<'_>, home: &str) -> Result<(), String> {
    p.open(&format!("{home}drive")).await?;
    a_page_that_asks(p).await?;
    a_prompt_gets_words(p).await?;
    // A page that has loaded again begins again.
    p.open(&format!("{home}two")).await?;
    p.eval("window.seen = []; 1").await?;
    a_page_that_insists_can_be_stopped(p).await?;
    a_page_that_goes_while_asking(p, home).await
}

async fn a_page_that_asks(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "a_page_that_asks";
    let (page, unseen) = (Driven::new(&p.web), Cursor::default());
    let agent = Steps {
        page: &page,
        executor: p.ex,
        by: None,
    };
    let delete = named(&outline(p).await?, "button", "Delete")?;
    let start = Instant::now();
    let click = agent.act(Act::Click(delete.clone()), &unseen).await;
    let asked = click.map_err(|e| e.message)?;
    let text = "the page asks: confirm \"Delete it?\" (answer it with dialog)";
    check(
        start.elapsed() < SOON && asked.text().ends_with(text),
        STEP,
        &(start.elapsed(), &asked),
    )?;
    // Anything else says the same at once, and isn't done later.
    let start = Instant::now();
    let again = agent.act(Act::Click(delete), &unseen).await;
    let read = agent.script(drive::read()).await;
    check(
        start.elapsed() < Duration::from_millis(200)
            && again.as_ref().is_err_and(|e| e.message.ends_with(text))
            && read.as_ref().is_err_and(|e| e.message.ends_with(text)),
        STEP,
        &(&again, &read),
    )?;
    let yes = agent.reply(Reply::Accept(None)).await;
    let seen = p.eval("seen.splice(0)").await?;
    check(
        yes.as_ref().is_ok_and(|c| c.asks.is_none()) && seen == json!(["deleted true"]),
        STEP,
        &(&yes, &seen),
    )?;
    let nothing = agent.reply(Reply::Dismiss).await;
    check(nothing.is_err(), STEP, &nothing)
}

async fn a_prompt_gets_words(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "a_prompt_gets_words";
    let (page, unseen) = (Driven::new(&p.web), Cursor::default());
    let agent = Steps {
        page: &page,
        executor: p.ex,
        by: None,
    };
    let call = named(&outline(p).await?, "button", "Call it")?;
    let mut seen = vec![];
    for reply in [
        Reply::Accept(Some("Grace \"G\"".into())),
        Reply::Accept(None),
        Reply::Dismiss,
    ] {
        p.eval("document.getElementById('placed').textContent = ''")
            .await?;
        let asked = agent
            .act(Act::Click(call.clone()), &unseen)
            .await
            .map_err(|e| e.message)?;
        let text = "Ada".to_string();
        check(
            asked
                .asks
                .as_ref()
                .is_some_and(|d| d.asks == Asks::Prompt { text }),
            STEP,
            &asked,
        )?;
        // What came of the click, not only of the answer.
        let done = agent.reply(reply).await.map_err(|e| e.message)?;
        check(done.lines.iter().any(|l| l.contains("Called")), STEP, &done)?;
        seen.push(p.eval("seen.splice(0)").await?);
    }
    check(
        seen == [
            json!(["name Grace \"G\""]),
            json!(["name Ada"]),
            json!(["name null"]),
        ],
        STEP,
        &seen,
    )
}

async fn a_page_that_insists_can_be_stopped(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "a_page_that_insists_can_be_stopped";
    let page = p.web.page();
    drop(page.call(
        fuxx_browser_ui::engine::World::Page,
        "for (let i = 0; i < 20; i++) seen.push(confirm('Stay?'))",
        &serde_json::Map::new(),
    ));
    for i in 0..4 {
        let asked = p.asks(STEP).await?;
        check(asked.insists == (i == 3), STEP, &(i, &asked))?;
        page.reply(if i < 3 {
            Reply::Accept(None)
        } else {
            Reply::Stop
        });
    }
    let seen = p
        .eval("[seen.filter(Boolean).length, seen.splice(0).length]")
        .await?;
    check(
        seen == json!([3, 20]) && page.dialog().is_none(),
        STEP,
        &seen,
    )
}

/// Whatever takes the page away answers No first: WebKit ends the app when a question is never answered.
async fn a_page_that_goes_while_asking(p: &mut Picker<'_>, home: &str) -> Result<(), String> {
    const STEP: &str = "a_page_that_goes_while_asking";
    let ask = "setTimeout(() => confirm('Leave?')); 1";
    p.open(&format!("{home}drive")).await?;
    p.eval(ask).await?;
    p.asks(STEP).await?;
    p.web.page().reload();
    check(p.web.page().dialog().is_none(), STEP, &"reload")?;
    p.open(&format!("{home}two")).await?;
    p.eval(ask).await?;
    p.asks(STEP).await?;
    // Another address, as from the address field.
    p.open(&format!("{home}drive")).await?;
    check(p.web.page().dialog().is_none(), STEP, &"load")?;
    // The tab closes right after (`steps`), with this one still open.
    p.eval(ask).await?;
    p.asks(STEP).await.map(|_| ())
}
