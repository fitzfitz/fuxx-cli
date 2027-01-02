//! The self-test's cursor while the page is its agent's: there from the start, in sight whatever the page does, and behind the
//! loader. It looks into fuxx's closed roots, which `hold` keeps by then. Must not: say when it is there (`Driver::hold` does).

use fuxx_browser::drive::{self, Cursor};
use serde_json::json;

use super::cursor::cursor;
use super::drive::{named, outline, run};
use super::events::check;
use super::hold::{AT, held, inside, script};
use super::pick::Picker;

pub(super) async fn steps(p: &Picker<'_>) -> Result<(), String> {
    the_cursor_is_there_from_the_start(p).await?;
    it_stays_in_sight(p).await
}

/// On a page its agent touched nothing in: where it was on the one before, as far as the window goes; near the middle when it
/// was on none.
async fn the_cursor_is_there_from_the_start(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "the_cursor_is_there_from_the_start";
    let place = "[one('.cursor').style.transform, one('.why').style.display]";
    let middle = p
        .eval("`translate(${Math.round(innerWidth / 2)}px, ${Math.round(innerHeight / 2 + 40)}px)`")
        .await?;
    let corner = p
        .eval("`translate(${innerWidth - 28}px, ${innerHeight - 28}px)`")
        .await?;
    for (at, wanted) in [
        (Some(AT), json!("translate(200px, 90px)")),
        (Some((9999, 9999)), corner),
        (None, middle),
    ] {
        run(p, script(drive::cursor_gone_js())).await?;
        run(p, cursor().rests(at)).await?;
        let seen = inside(p, "data-fuxx-cursor", place).await?;
        check(seen == json!([wanted, "none"]), STEP, &(at, &seen))?;
    }
    // One that is there stays where it is.
    run(p, held(true)).await?;
    run(p, cursor().rests(Some(AT))).await?;
    let seen = inside(p, "data-fuxx-cursor", place).await?;
    check(seen[0] != json!("translate(200px, 90px)"), STEP, &seen)
}

/// What it points to is scrolled away, or hidden; and one call of several brings it up while the loader is there.
async fn it_stays_in_sight(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "it_stays_in_sight";
    let to = named(&outline(p).await?, "button", "Add a row")?;
    let still = Cursor {
        moves: false,
        ..cursor()
    };
    // As the page tells of a scroll: one that isn't on a screen does when it is drawn next.
    let told = "dispatchEvent(new Event('scroll')); 1";
    let seen = "(() => { const r = one('.drop').getBoundingClientRect(); \
         return r.left >= 0 && r.top >= 0 && r.left < innerWidth && r.top < innerHeight && [r.left, r.top]; })()";
    run(p, still.to(Some(&to), false)).await?;
    for away in ["translateY(-3000px)", "translateY(3000px)"] {
        let move_it = format!("document.getElementById('add').style.transform = '{away}'; {told}");
        p.eval(&move_it).await?;
        let place = inside(p, "data-fuxx-cursor", seen).await?;
        check(place.is_array(), STEP, &(away, &place))?;
    }
    let hide = "document.getElementById('add').style.transform = ''; \
         document.getElementById('add').style.display = 'none'; ";
    let before = inside(p, "data-fuxx-cursor", seen).await?;
    p.eval(&format!("{hide}{told}")).await?;
    let hidden = inside(p, "data-fuxx-cursor", seen).await?;
    check(hidden == before, STEP, &(&before, &hidden))?;
    p.eval("document.getElementById('add').style.display = ''; 1")
        .await?;

    run(p, held(true)).await?;
    run(p, still.to(Some(&to), false)).await?;
    let behind = "one('.body').classList.contains('back')";
    let works = inside(p, "data-fuxx-cursor", behind).await?;
    run(p, held(false)).await?;
    let acts = inside(p, "data-fuxx-cursor", behind).await?;
    check(
        (&works, &acts) == (&json!(true), &json!(false)),
        STEP,
        &(&works, &acts),
    )
}
