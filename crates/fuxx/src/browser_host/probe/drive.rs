//! The self-test's driving (Browser 2): what an agent does to a page, in a real engine, on a page that has replaced some of
//! JavaScript's own. Must not: act on the page but through `fuxx_browser::drive`, except to look at what came of it.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use fuxx_browser::drive::{
    self, Act, Caused, Cursor, Driver, Find, Recorded, Ref, Script, Scroll, Seen, Upload,
};
use fuxx_browser::scripts::{Node, Snapshot};
use fuxx_browser_ui::engine::{Engine, World};
use fuxx_browser_ui::steps::{Reach, Steps};
use fuxx_browser_ui::surface::Surface;
use fuxx_browser_ui::window::probe::unused_port;
use fuxx_ui::platform::web_answer::within;
use fuxx_wire::scripting::ApiError;

use super::ANSWER_LIMIT;
use super::events::check;
use super::pick::Picker;

/// How long what a page does later (a file read, a request) may take.
const LATER: Duration = Duration::from_secs(2);

/// Every step on `home`'s `/drive`, each checked; what was seen.
pub(super) async fn steps(p: &mut Picker<'_>, home: &str) -> Result<Value, String> {
    p.open(&format!("{home}drive")).await?;
    the_console_from_the_first_line(p).await?;
    refs_last(p).await?;
    a_page_cannot_name_a_ref(p).await?;
    react_hears_a_fill(p).await?;
    hover_shows_a_css_menu(p).await?;
    a_shut_field_takes_nothing(p).await?;
    scroll_and_drag(p).await?;
    an_upload_arrives(p).await?;
    check_and_select(p).await?;
    a_part_is_found(p).await?;
    let requests = requests_with_their_status(p).await?;
    a_click_says_what_changed(p).await?;
    let restless = a_restless_page_answers_in_time(p).await?;
    a_click_that_leaves_waits_for_the_page(p, home).await?;
    // Chrome shows its own page where one didn't come; WebKit keeps the one before.
    p.open(&format!("{home}drive")).await?;
    // A new page has no refs of the old one's.
    let old = named(&outline(p).await?, "button", "Add a row")?;
    p.open(&format!("{home}two")).await?;
    let gone = run(p, drive::act(&Act::Click(old.clone()))).await?;
    check(
        gone == json!({ "error": format!("unknown ref {old}") }),
        "a_new_page_has_no_refs",
        &gone,
    )?;
    Ok(json!({ "requests": requests, "restless_ms": restless }))
}

/// The page as an agent's tab reaches it.
pub(super) struct Driven<'a> {
    web: &'a dyn Surface,
    kept: RefCell<Option<Seen>>,
    pub(super) driver: RefCell<Driver>,
}

impl<'a> Driven<'a> {
    pub(super) fn new(web: &'a dyn Surface) -> Self {
        let (kept, driver) = Default::default();
        Self { web, kept, driver }
    }
}

impl Reach for Driven<'_> {
    fn page<R>(&self, f: impl FnOnce(&dyn Engine) -> R) -> Result<R, ApiError> {
        Ok(f(self.web.page()))
    }

    fn keep(&self, before: Option<Seen>) {
        self.kept.replace(before);
    }

    fn kept(&self) -> Option<Seen> {
        self.kept.take()
    }

    fn driver<R>(&self, f: impl FnOnce(&mut Driver) -> R) -> Result<R, ApiError> {
        Ok(f(&mut self.driver.borrow_mut()))
    }
}

/// What `act` causes, by the path every agent's act takes.
async fn caused(p: &Picker<'_>, act: Act) -> Result<Caused, String> {
    let steps = Steps {
        page: &Driven::new(&*p.web),
        executor: p.ex,
        by: None,
    };
    let unseen = Cursor::default();
    steps.act(act, &unseen).await.map_err(|e| e.message)
}

async fn a_click_says_what_changed(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "a_click_says_what_changed";
    let page = outline(p).await?;
    let add = caused(p, Act::Click(named(&page, "button", "Add a row")?)).await?;
    check(
        add.lines.len() == 1
            && add.lines[0].starts_with("+ [e")
            && add.lines[0].ends_with("] button \"Remove\"")
            && add.url.is_none()
            && add.errors.is_empty(),
        STEP,
        &add,
    )?;
    // Nothing to see for a while, then all of it: the request is waited for.
    let order = caused(p, Act::Click(named(&page, "button", "Order")?)).await?;
    check(
        order.lines.iter().any(|l| l.contains("Order placed"))
            && order.errors == ["no receipt for order 7"],
        STEP,
        &order,
    )
}

async fn a_restless_page_answers_in_time(p: &Picker<'_>) -> Result<u64, String> {
    const STEP: &str = "a_restless_page_answers_in_time";
    // Not a timer: a page out of sight has its timers held back.
    p.eval(
        "window.clock = new MessageChannel(); clock.port1.onmessage = () => { clock.port2.postMessage(0); \
         document.getElementById('echo').textContent = 'tick ' + performance.now() }; clock.port2.postMessage(0); 1",
    )
    .await?;
    let add = named(&outline(p).await?, "button", "Add a row")?;
    let start = Instant::now();
    let came = caused(p, Act::Click(add)).await?;
    let took = start.elapsed();
    p.eval("clock.port1.close(); 1").await?;
    check(
        (Duration::from_millis(900)..Duration::from_millis(1300)).contains(&took)
            && came.lines[0].contains("\"Remove\"")
            && came.lines.iter().any(|l| l.contains("tick")),
        STEP,
        &(took, &came),
    )?;
    Ok(took.as_millis() as u64)
}

async fn a_click_that_leaves_waits_for_the_page(
    p: &mut Picker<'_>,
    home: &str,
) -> Result<(), String> {
    const STEP: &str = "a_click_that_leaves_waits_for_the_page";
    let leave = named(&outline(p).await?, "link", "Leave")?;
    let left = caused(p, Act::Click(leave)).await?;
    check(
        left.url == Some(format!("{home}slow"))
            && left.title.as_deref() == Some("page two")
            && left.lines == ["+ heading \"Page two\" [level=1]"],
        STEP,
        &left,
    )?;
    // One that never comes is the act's error.
    let dead = format!("http://127.0.0.1:{}/", unused_port()?);
    p.open(&format!("{home}drive")).await?;
    p.eval(&format!(
        "document.querySelector('a[href=\"/slow\"]').href = '{dead}'"
    ))
    .await?;
    let leave = named(&outline(p).await?, "link", "Leave")?;
    let failed = caused(p, Act::Click(leave)).await;
    check(
        failed
            .as_ref()
            .is_err_and(|e| e.starts_with("the page failed to load: ")),
        STEP,
        &failed,
    )
}

async fn the_console_from_the_first_line(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "the_console_from_the_first_line";
    let first = recorded(p, 0).await?;
    let lines: Vec<String> = first.console.iter().map(|l| l.to_string()).collect();
    check(
        lines.len() == 3
            && lines[0] == "log: first line {n: 1, list: [1, 2]}"
            && lines[1] == "error: TypeError: no such thing"
            && lines[2].starts_with("warn: xxx")
            && first.console[2].text.chars().count() == 500,
        STEP,
        &lines,
    )?;
    // Only what is new, and no more than is kept.
    p.eval("for (let i = 0; i < 250; i++) console.info('n', i); console.log === console.log")
        .await?;
    p.eval("setTimeout(() => { throw new Error('late') }); Promise.reject('no'); 1")
        .await?;
    p.eval("(() => { const i = new Image(); i.src = '/nowhere.png?key=1'; document.body.append(i); })()")
        .await?;
    let deadline = Instant::now() + LATER;
    loop {
        let next = recorded(p, first.last).await?;
        let texts: Vec<&str> = next.console.iter().map(|l| l.text.as_str()).collect();
        let errors: Vec<&str> = (next.console.iter())
            .filter(|l| l.level == "error")
            .map(|l| l.text.as_str())
            .collect();
        if errors.contains(&"Uncaught Error: late")
            && errors.contains(&"Unhandled rejection: no")
            && errors.contains(&"Failed to load resource /nowhere.png?key=1")
        {
            check(next.console.len() == 200, STEP, &next.console.len())?;
            // What an agent typed wasn't the page's mistake.
            check(errors.len() == 3, STEP, &errors)?;
            check(
                texts.contains(&"n 249") && !texts.contains(&"n 0"),
                STEP,
                &texts,
            )?;
            return Ok(());
        }
        check(Instant::now() < deadline, STEP, &errors)?;
        p.ex.timer(Duration::from_millis(20)).await;
    }
}

async fn refs_last(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "refs_last";
    let before = outline(p).await?;
    let add = named(&before, "button", "Add a row")?;
    act(p, Act::Click(add.clone())).await?;
    let after = outline(p).await?;
    let row = named(&after, "button", "Remove")?;
    let old: Vec<_> = before
        .nodes
        .iter()
        .filter_map(|n| n.r#ref.clone())
        .collect();
    let still: Vec<_> = (after.nodes.iter())
        .filter_map(|n| n.r#ref.clone())
        .filter(|r| *r != row.to_string())
        .collect();
    check(
        named(&after, "button", "Add a row")? == add
            && old == still
            && !old.contains(&row.to_string()),
        STEP,
        &(&old, &still, &row),
    )?;
    // One that left the page is unknown.
    p.eval("document.getElementById('rows').replaceChildren()")
        .await?;
    let gone = run(p, drive::act(&Act::Click(row.clone()))).await?;
    check(
        gone == json!({ "error": format!("unknown ref {row}") }),
        STEP,
        &gone,
    )
}

async fn a_page_cannot_name_a_ref(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "a_page_cannot_name_a_ref";
    let page = outline(p).await?;
    let add = named(&page, "button", "Add a row")?;
    // The page says its own button is that one.
    p.eval(&format!(
        "document.getElementById('wrong').setAttribute('data-fuxx-ref', '{add}')"
    ))
    .await?;
    act(p, Act::Click(add)).await?;
    let came = p
        .eval("[document.querySelectorAll('#rows li').length, seen]")
        .await?;
    check(came == json!([1, []]), STEP, &came)?;
    // A form whose field is called `children` is still read (and by its own name).
    let children = named(&page, "textbox", "Children")?;
    act(p, Act::Fill(children, "3".into())).await
}

async fn react_hears_a_fill(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "react_hears_a_fill";
    let name = named(&outline(p).await?, "textbox", "Name")?;
    act(p, Act::Fill(name, "Ada".into())).await?;
    act(p, Act::Press("!".into())).await?;
    let came = p
        .eval("[document.getElementById('echo').textContent, seen.splice(0)]")
        .await?;
    // Older handlers go by `keyCode` and `charCode`.
    check(
        came == json!(["Hi Ada!", ["key ! 33", "press 33"]]),
        STEP,
        &came,
    )
}

async fn hover_shows_a_css_menu(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "hover_shows_a_css_menu";
    let page = outline(p).await?;
    check(named(&page, "link", "Profile").is_err(), STEP, &"open")?;
    act(p, Act::Hover(named(&page, "button", "Menu")?)).await?;
    let profile = named(&outline(p).await?, "link", "Profile")?;
    // What opened stays open while something in it is clicked.
    act(p, Act::Click(profile)).await?;
    let seen = p.eval("seen.splice(0)").await?;
    check(seen == json!(["enter", "profile block"]), STEP, &seen)?;
    // And closes with the next thing done elsewhere, leaving nothing behind.
    act(p, Act::Press("a".into())).await?;
    let seen = p
        .eval("[seen.splice(0), document.adoptedStyleSheets.length, document.querySelectorAll('[data-fuxx-hover]').length]")
        .await?;
    let closed = named(&outline(p).await?, "link", "Profile").is_err();
    check(seen == json!([["leave"], 0, 0]) && closed, STEP, &seen)?;
    // And when you take the page over: the mouse goes with the agent's cursor.
    let menu = named(&outline(p).await?, "button", "Menu")?;
    run(p, Cursor::default().to(Some(&menu), false)).await?;
    act(p, Act::Hover(menu)).await?;
    run(
        p,
        Script {
            body: drive::cursor_gone_js().to_string(),
            args: serde_json::Map::new(),
        },
    )
    .await?;
    let seen = p.eval("seen.splice(0)").await?;
    let closed = named(&outline(p).await?, "link", "Profile").is_err();
    check(seen == json!(["enter", "leave"]) && closed, STEP, &seen)
}

/// What a person can't type in, an agent is told so.
async fn a_shut_field_takes_nothing(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "a_shut_field_takes_nothing";
    let set = |with: &str| {
        let js = format!(
            "(() => {{ const f = document.getElementById('name'); {with}; return f.value; }})()"
        );
        async move { p.eval(&js).await }
    };
    let was = set("f.setAttribute('aria-label', 'Shut')").await?;
    let field = named(&outline(p).await?, "textbox", "Shut")?;
    for (shuts, opens, why) in [
        ("f.disabled = true", "f.disabled = false", "is disabled"),
        (
            "f.readOnly = true",
            "f.readOnly = false",
            "can only be read",
        ),
    ] {
        set(shuts).await?;
        let said = run(p, drive::act(&Act::Fill(field.clone(), "x".into()))).await?;
        let now = set(opens).await?;
        check(
            said["error"] == json!(format!("{field} {why}")) && now == was,
            STEP,
            &(&said, &now),
        )?;
    }
    set("f.removeAttribute('aria-label')").await.map(|_| ())
}

async fn scroll_and_drag(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "scroll_and_drag";
    let page = outline(p).await?;
    p.eval("scrollTo(0, 0)").await?;
    let by = |on, pages| Act::Scroll(Scroll::By { on, pages });
    act(p, by(None, 1.0)).await?;
    let inner = found(p, Find::TestId("inner".into())).await?;
    check(inner.len() == 1, STEP, &inner)?;
    act(p, by(Some(reference(&inner[0])?), 0.5)).await?;
    let at = p
        .eval("[scrollY > 100, document.getElementById('inner').scrollTop]")
        .await?;
    check(at == json!([true, 20]), STEP, &at)?;
    let handle = named(&page, "button", "Handle")?;
    act(p, Act::Scroll(Scroll::To(handle.clone()))).await?;
    let (card, lane) = (
        named(&page, "button", "Card")?,
        named(&page, "button", "Lane")?,
    );
    let drag = |from: &Ref, to: &Ref| Act::Drag {
        from: from.clone(),
        to: to.clone(),
    };
    act(p, drag(&card, &lane)).await?;
    act(p, drag(&handle, &lane)).await?;
    let seen = p.eval("seen.splice(0)").await?;
    check(
        seen == json!(["drop card 7", "moved true to lane"]),
        STEP,
        &seen,
    )?;
    // What takes no drop says so.
    let refused = run(p, drive::act(&drag(&card, &handle))).await?;
    check(
        refused == json!({ "error": format!("{handle} takes nothing dropped on it") }),
        STEP,
        &refused,
    )
}

async fn an_upload_arrives(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "an_upload_arrives";
    // By the button a page has in place of its hidden field.
    let button = named(&outline(p).await?, "button", "Choose a file")?;
    let file = Upload {
        name: "notes.txt".into(),
        mime: "text/plain".into(),
        base64: "aGVsbG8=".into(),
    };
    act(p, Act::Upload(button, file)).await?;
    let deadline = Instant::now() + LATER;
    loop {
        let seen = p.eval("seen").await?;
        if seen == json!(["file notes.txt text/plain 5 hello"]) {
            p.eval("seen.splice(0)").await?;
            return Ok(());
        }
        check(Instant::now() < deadline, STEP, &seen)?;
        p.ex.timer(Duration::from_millis(20)).await;
    }
}

async fn check_and_select(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "check_and_select";
    let page = outline(p).await?;
    let agree = named(&page, "checkbox", "Agree")?;
    for on in [true, true, false] {
        act(p, Act::Check(agree.clone(), on)).await?;
    }
    let dark = named(&page, "switch", "Dark")?;
    act(p, Act::Check(dark, true)).await?;
    let small = named(&page, "radio", "Small")?;
    act(p, Act::Check(small.clone(), true)).await?;
    let radio = run(p, drive::act(&Act::Check(small.clone(), false))).await?;
    let plan = named(&page, "combobox", "Plan")?;
    act(p, Act::Select(plan.clone(), "Pro".into())).await?;
    let none = run(p, drive::act(&Act::Select(plan.clone(), "Team".into()))).await?;
    let button = named(&page, "button", "Add a row")?;
    let not = run(p, drive::act(&Act::Check(button.clone(), true))).await?;
    let seen = p
        .eval("[seen.splice(0), document.getElementById('dark').getAttribute('aria-checked')]")
        .await?;
    check(
        seen == json!([["agree true", "agree false", "plan p"], "true"])
            && radio["error"]
                == json!(format!(
                    "{small} is a radio button: check another one instead"
                ))
            && none["error"] == json!(format!("no option \"Team\" in {plan} (it has: Basic, Pro)"))
            && not["error"] == json!(format!("{button} can't be checked")),
        STEP,
        &(&seen, &radio, &none, &not),
    )
}

async fn a_part_is_found(p: &Picker<'_>) -> Result<(), String> {
    const STEP: &str = "a_part_is_found";
    let add = named(&outline(p).await?, "button", "Add a row")?;
    let role = Find::Role {
        role: "button".into(),
        name: Some("add a".into()),
    };
    let by_role = found(p, role).await?;
    let by_text = found(p, Find::Text("add a row".into())).await?;
    let by_label = found(p, Find::Label("name".into())).await?;
    let nothing = found(p, Find::Text("nowhere".into())).await?;
    check(
        by_role.len() == 1
            && reference(&by_role[0])? == add
            && by_text == by_role
            && by_label.len() == 1
            && by_label[0].role == "textbox"
            && nothing.is_empty(),
        STEP,
        &(&by_role, &by_text, &by_label, &nothing),
    )
}

async fn requests_with_their_status(p: &Picker<'_>) -> Result<Vec<String>, String> {
    const STEP: &str = "requests_with_their_status";
    let before = recorded(p, 0).await?.last;
    let port = unused_port()?;
    let native = p
        .eval(&format!(
            "(() => {{ fetch('/src/Card.tsx', {{ method: 'POST' }}); fetch('/gone').catch(() => 0); \
             fetch('http://127.0.0.1:{port}/').catch(() => 0); const x = new XMLHttpRequest(); \
             x.open('GET', '/two'); x.send(); return [String(fetch), fetch.name, \
             x instanceof XMLHttpRequest, Object.keys(window).filter((k) => /fuxx/i.test(k))]; }})()"
        ))
        .await?;
    check(
        native[0]
            .as_str()
            .is_some_and(|s| s.contains("[native code]"))
            && native[2] == json!(true)
            && native[3] == json!([]),
        STEP,
        &native,
    )?;
    let deadline = Instant::now() + LATER;
    loop {
        let read = recorded(p, before).await?;
        if read.requests.len() == 4 && read.requests.iter().all(|r| r.ms.is_some()) {
            let mut said: Vec<_> = (read.requests.iter())
                .map(|r| {
                    let path = r.url.split('/').skip(3).collect::<Vec<_>>().join("/");
                    format!("{} /{path} {:?}", r.method, r.status)
                })
                .collect();
            said.sort();
            let refused = read.requests.iter().any(|r| r.error.is_some());
            let errors: Vec<_> = read.console.iter().map(|l| l.to_string()).collect();
            check(
                said == [
                    "GET / None",
                    "GET /gone Some(404)",
                    "GET /two Some(200)",
                    "POST /src/Card.tsx Some(200)",
                ] && refused
                    && errors
                        .iter()
                        .any(|e| e.starts_with("error: Failed to load resource (404) GET ")),
                STEP,
                &(&said, &errors),
            )?;
            return Ok(said);
        }
        check(Instant::now() < deadline, STEP, &read)?;
        p.ex.timer(Duration::from_millis(20)).await;
    }
}

/// `script`'s answer, in fuxx's world.
pub(super) async fn run(p: &Picker<'_>, script: Script) -> Result<Value, String> {
    let page = p.web.page();
    within(
        page.call(World::Fuxx, &script.body, &script.args),
        ANSWER_LIMIT,
        p.ex,
    )
    .await
}

/// `what` done, or why not.
pub(super) async fn act(p: &Picker<'_>, what: Act) -> Result<(), String> {
    let name = format!("{what:?}");
    let done = run(p, drive::act(&what)).await?;
    check(done == json!({ "ok": true }), &name, &done)
}

pub(super) async fn outline(p: &Picker<'_>) -> Result<Snapshot, String> {
    let value = run(p, drive::outline()).await?;
    serde_json::from_value(value).map_err(|e| format!("the outline didn't parse: {e}"))
}

async fn found(p: &Picker<'_>, by: Find) -> Result<Vec<Node>, String> {
    let value = run(p, drive::find(&by)).await?;
    serde_json::from_value(value).map_err(|e| format!("{by:?} didn't parse: {e}"))
}

pub(super) async fn recorded(p: &Picker<'_>, after: u64) -> Result<Recorded, String> {
    let script = drive::recorded(after);
    let page = p.web.page();
    let read = page.call(World::Page, &script.body, &script.args);
    Ok(Recorded::read(&within(read, ANSWER_LIMIT, p.ex).await?))
}

fn reference(node: &Node) -> Result<Ref, String> {
    (node.r#ref.as_deref())
        .ok_or_else(|| format!("no ref on {node:?}"))?
        .parse()
}

/// The ref of the control with this role and name.
pub(super) fn named(page: &Snapshot, role: &str, name: &str) -> Result<Ref, String> {
    (page.nodes.iter())
        .find(|n| n.role == role && n.name == name)
        .ok_or_else(|| format!("no {role} {name:?} in {:?}", page.nodes))
        .and_then(reference)
}
