//! The self-test's cursor and turns (Browser 2): what shows where an agent acts is out of everyone's way, and an agent
//! waits while someone types in the page or has taken it over. Must not: act on the page but by its own engine's keys and
//! clicks, or by an agent's steps.

use std::time::{Duration, Instant};

use futures::future::join;
use objc2_app_kit::NSEventModifierFlags;
use serde_json::{Value, json};

use fuxx_browser::drive::{Act, Cursor, Driver, Ref, Shows, Who};
use fuxx_browser_ui::steps::{Asked, Steps};
use fuxx_ui::platform::web_answer::within;

use super::drive::{Driven, named, outline, run};
use super::events::check;
use super::pick::Picker;
use super::{ANSWER_LIMIT, LOAD_POLL};
use crate::logos::{Logo, LogoArt};

/// `a` on the keyboard.
pub(super) const KEY_A: u16 = 0;

pub(super) fn cursor() -> Cursor {
    Cursor {
        mark: Logo::Antigravity.mark().unwrap_or_default(),
        why: Some("Adding a row to see it change".into()),
        moves: true,
        clicks: false,
    }
}

pub(super) async fn steps(p: &mut Picker<'_>, home: &str) -> Result<Value, String> {
    p.open(&format!("{home}drive")).await?;
    let glides = the_cursor_takes_no_click(p).await?;
    taking_over_stops_a_step_on_its_way(p).await?;
    typing_holds_the_agent(p).await?;
    p.open(&format!("{home}pick")).await?;
    no_cursor_in_a_screenshot(p).await?;
    Ok(json!({ "glides": glides }))
}

/// The middle of the element `selector` finds.
pub(super) async fn middle_of(p: &Picker<'_>, selector: &str) -> Result<(f64, f64), String> {
    let at = format!(
        "(() => {{ const r = document.querySelector('{selector}').getBoundingClientRect(); \
         return [r.x + r.width / 2, r.y + r.height / 2]; }})()"
    );
    let at = p.eval(&at).await?;
    let side = |n: usize| at[n].as_f64().ok_or("no place");
    Ok((side(0)?, side(1)?))
}

async fn the_cursor_takes_no_click(p: &Picker<'_>) -> Result<bool, String> {
    const STEP: &str = "the_cursor_takes_no_click";
    let page = outline(p).await?;
    let (menu, add) = (
        named(&page, "button", "Menu")?,
        named(&page, "button", "Add a row")?,
    );
    let first = run(p, cursor().to(Some(&menu), false)).await?;
    let there = Cursor::place(&first).is_some();
    check(
        first["ok"] == true && first["glides"] == false && there,
        STEP,
        &first,
    )?;
    let second = run(p, cursor().to(Some(&add), false)).await?;
    check(second["ok"] == true, STEP, &second)?;
    let (x, y) = middle_of(p, "#add").await?;
    let seen = p
        .eval(&format!(
            "[document.querySelectorAll('[data-fuxx-cursor]').length, \
             document.querySelector('[data-fuxx-cursor]').shadowRoot, document.elementFromPoint({x}, {y}).id]"
        ))
        .await?;
    check(seen == json!([1, null, "add"]), STEP, &seen)?;
    p.click(x, y, NSEventModifierFlags::empty())?;
    // The page's own process takes the click when it comes to it.
    let deadline = Instant::now() + ANSWER_LIMIT;
    loop {
        let rows = p.eval("document.querySelectorAll('#rows li').length");
        if rows.await? == 1 {
            break;
        }
        check(Instant::now() < deadline, STEP, &"the click didn't arrive")?;
        p.ex.timer(LOAD_POLL).await;
    }
    let gone: Ref = "e999".parse()?;
    let unknown = run(p, cursor().to(Some(&gone), false)).await?;
    check(
        unknown == json!({"error": "unknown ref e999"}),
        STEP,
        &unknown,
    )?;
    Ok(Cursor::glides(&second))
}

fn claude() -> Who {
    Who {
        id: 1,
        name: "Claude".into(),
        turns: true,
        thinks: true,
    }
}

fn asked_now() -> Asked {
    Asked {
        who: claude(),
        at: Instant::now(),
    }
}

/// You see the cursor go to a button, and take the page over before it is pressed.
async fn taking_over_stops_a_step_on_its_way(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "taking_over_stops_a_step_on_its_way";
    let add = named(&outline(p).await?, "button", "Add a row")?;
    let rows = || p.eval("document.querySelectorAll('#rows li').length");
    let before = rows().await?;
    for stops in ["taken", "over"] {
        let page = Driven::new(&*p.web);
        let by = asked_now();
        let agent = Steps {
            page: &page,
            executor: p.ex,
            by: Some(&by),
        };
        agent.turn().await.map_err(|e| e.message)?;
        page.driver.borrow_mut().step(claude(), Instant::now());
        // As it is clicked: the cursor and the look before the act are still to come.
        let stop = async {
            let mut driver = page.driver.borrow_mut();
            match stops {
                "taken" => driver.take(),
                _ => driver.ended(claude().id, Instant::now()),
            }
        };
        let moves = cursor();
        let (click, ()) = join(agent.act(Act::Click(add.clone()), &moves), stop).await;
        check(
            click.as_ref().is_err_and(|e| e.message.contains(stops)),
            STEP,
            &(stops, &click),
        )?;
        check(rows().await? == before, STEP, &"it was clicked")?;
        let left = p
            .eval("document.querySelectorAll('[data-fuxx-cursor]').length")
            .await?;
        check(left == json!(0), STEP, &(stops, "its cursor is left"))?;
    }
    Ok(())
}

async fn typing_holds_the_agent(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "typing_holds_the_agent";
    let page = Driven::new(&*p.web);
    let who = claude();
    let turn = || async {
        let by = asked_now();
        let agent = Steps {
            page: &page,
            executor: p.ex,
            by: Some(&by),
        };
        agent.turn().await
    };
    let start = Instant::now();
    let free = turn().await;
    check(
        free.is_ok() && start.elapsed() < Duration::from_millis(300),
        STEP,
        &(&free, start.elapsed()),
    )?;

    p.eval("document.getElementById('name').focus(); 1").await?;
    p.web.take_keyboard();
    p.key("a", KEY_A, NSEventModifierFlags::empty())?;
    // Chrome hears a key on another way than a script.
    let deadline = Instant::now() + ANSWER_LIMIT;
    while p
        .eval("document.getElementById('name').value.endsWith('a')")
        .await?
        != json!(true)
    {
        check(Instant::now() < deadline, STEP, &"the key never came")?;
        p.ex.timer(LOAD_POLL).await;
    }
    let start = Instant::now();
    let meanwhile = async {
        p.ex.timer(Duration::from_millis(500)).await;
        matches!(
            page.driver.borrow().shows(Instant::now()),
            Some(Shows::Typing(_))
        )
    };
    let (held, said) = join(turn(), meanwhile).await;
    let took = start.elapsed();
    check(
        held.is_ok()
            && said
            && (Duration::from_millis(1200)..Duration::from_millis(2500)).contains(&took),
        STEP,
        &(&held, said, took),
    )?;

    // Taken over, it goes on as soon as it is given back.
    page.driver.borrow_mut().step(who.clone(), Instant::now());
    page.driver.borrow_mut().take();
    let start = Instant::now();
    let back = async {
        p.ex.timer(Duration::from_millis(600)).await;
        Driver::give(&mut page.driver.borrow_mut(), Instant::now());
    };
    let (held, ()) = join(turn(), back).await;
    let took = start.elapsed();
    check(
        held.is_ok() && (Duration::from_millis(600)..Duration::from_millis(1500)).contains(&took),
        STEP,
        &(&held, took),
    )
}

async fn no_cursor_in_a_screenshot(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "no_cursor_in_a_screenshot";
    let shot = || within(p.web.page().screenshot(None), ANSWER_LIMIT, p.ex);
    let save = named(&outline(p).await?, "button", "Save it")?;
    // The cursor brings what it goes to into the middle: the page stands where it will.
    run(p, cursor().to(Some(&save), true)).await?;
    run(
        p,
        fuxx_browser::drive::Script {
            body: fuxx_browser::drive::cursor_gone_js().to_string(),
            args: serde_json::Map::new(),
        },
    )
    .await?;
    let before = shot().await?;
    run(p, cursor().to(Some(&save), true)).await?;
    let there = p.eval("document.querySelectorAll('[data-fuxx-cursor]').length");
    check(there.await? == 1, STEP, &"no cursor")?;
    let after = shot().await?;
    check(before == after, STEP, &(before.len(), after.len()))
}
