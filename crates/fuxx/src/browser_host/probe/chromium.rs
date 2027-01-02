//! The self-test on Chromium (Browser 3, `fuxx __pane-browser-probe chromium`): the page steps WebKit's page goes through,
//! on a Chrome this Mac has, by the plugin's helper built beside fuxx; and what only a browser of its own can do: be
//! killed, forget, and remember. `FUXX_PROBE_BROWSER` names another browser's program. Must not: use the person's own Chrome profile.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use futures::channel::mpsc;
use gpui::{App, AsyncApp, BackgroundExecutor, WindowHandle};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEventModifierFlags};
use serde_json::{Value, json};

use fuxx_base::proc::{self, RunOptions};
use fuxx_browser::pick::PageRect;
use fuxx_browser_ui::chromium::{Chromium, ChromiumPage, Setup};
use fuxx_browser_ui::engine::World;
use fuxx_browser_ui::surface::Surface;
use fuxx_browser_ui::window::probe::{serve_probe_pages, unused_port};
use fuxx_ui::platform::web_answer::within;

use super::events::check;
use super::hands::{Devtools, Hands};
use super::pick::Picker;
use super::view::ProbeView;
use super::{
    ANSWER_LIMIT, LOAD_POLL, asks, comments, cursor, drawn, drive, hold, only, open_window, pick,
};

const DEADLINE: Duration = Duration::from_secs(60);
/// The page's size in these steps, as WebKit's is there.
const SIZE: (f32, f32) = (400.0, 300.0);

/// Browsers a Chromium tab can run on, where macOS keeps them.
const BROWSERS: [&str; 2] = [
    "Google Chrome.app/Contents/MacOS/Google Chrome",
    "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
];

/// Never returns: 0 after a one-line JSON report, 1 with a message if something doesn't hold, 2 when it takes too long.
pub(crate) fn run_probe() -> ! {
    std::thread::spawn(|| {
        std::thread::sleep(DEADLINE);
        eprintln!("fuxx __pane-browser-probe chromium: no answer in 60 s");
        std::process::exit(2);
    });
    gpui_platform::application().run(|cx: &mut App| {
        let mtm = MainThreadMarker::new().expect("GPUI runs its callback on the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        cx.bind_keys(crate::new_bindings());
        cx.bind_keys(crate::key_bindings());
        cx.spawn(async move |cx: &mut AsyncApp| {
            let profile = std::env::temp_dir().join(format!("fuxx-probe-{}", std::process::id()));
            let done = run(&profile, mtm, cx).await;
            let _ = std::fs::remove_dir_all(&profile);
            match done {
                Ok(report) => {
                    println!("{report}");
                    cx.update(|cx| cx.quit());
                }
                Err(why) => {
                    eprintln!("fuxx __pane-browser-probe chromium: {why}");
                    std::process::exit(1);
                }
            }
        })
        .detach();
    });
    std::process::exit(0)
}

fn setup(profile: &Path) -> Result<Setup, String> {
    let asked = std::env::var_os("FUXX_PROBE_BROWSER").map(PathBuf::from);
    let homes = [Some("/".into()), fuxx_base::paths::home()];
    let apps = homes.into_iter().flatten();
    let first = apps
        .flat_map(|home: PathBuf| BROWSERS.map(|b| home.join("Applications").join(b)))
        .find(|path| path.exists());
    let chrome = asked
        .or(first)
        .ok_or("this Mac has no Chrome or Edge to test with")?;
    let fuxx = std::env::current_exe().map_err(|e| e.to_string())?;
    let helper = fuxx.with_file_name("fuxx-chromium");
    if !helper.exists() {
        return Err(format!("{} isn't built", helper.display()));
    }
    Ok(Setup {
        helper,
        chrome,
        profile: profile.to_path_buf(),
        scale: 2.0,
    })
}

/// What the steps make pages with.
struct Bench<'a> {
    chromium: Chromium,
    mtm: MainThreadMarker,
    ex: &'a BackgroundExecutor,
}

impl<'a> Bench<'a> {
    fn page(&self, keep_data: bool) -> Rc<ChromiumPage> {
        let page = Rc::new(ChromiumPage::new(
            self.chromium.clone(),
            keep_data,
            self.mtm,
        ));
        placed(&page);
        page
    }

    fn picker(&self, keep_data: bool) -> Picker<'a> {
        let page = self.page(keep_data);
        let (events, said) = mpsc::unbounded();
        page.listen(events);
        Picker {
            web: page.clone(),
            hands: Box::new(Devtools(page)),
            said,
            ex: self.ex,
        }
    }
}

/// `page` as large as WebKit's is in the same steps.
fn placed(page: &ChromiumPage) {
    let size = gpui::size(gpui::px(SIZE.0), gpui::px(SIZE.1));
    let bounds = gpui::Bounds::new(gpui::Point::default(), size);
    page.place(bounds, gpui::px(600.0), false);
}

async fn run(profile: &Path, mtm: MainThreadMarker, cx: &mut AsyncApp) -> Result<Value, String> {
    let started = Instant::now();
    let ex = cx.background_executor().clone();
    let home = format!("http://127.0.0.1:{}/", serve_probe_pages()?);
    let chromium = Chromium::new(setup(profile)?, cx.foreground_executor());
    let bench = Bench {
        chromium: chromium.clone(),
        mtm,
        ex: &ex,
    };
    a_script_given_up_never_runs(&bench).await?;
    let picking = pick::steps(bench.picker(false), &home).await?;
    in_a_tab(&chromium, &bench, &home, cx).await?;
    drawn::steps(&home, cx).await?;

    let mut driven = bench.picker(false);
    let driving = drive::steps(&mut driven, &home).await?;
    let pointer = cursor::steps(&mut driven, &home).await?;
    hold::steps(&mut driven, &home).await?;
    asks::steps(&mut driven, &home).await?;
    drop(driven);

    let mut p = bench.picker(false);
    only::a_request_in_full(&mut p, &home).await?;
    let playwright = only::a_test_in_a_watched_tab(&mut p, &chromium, &home, mtm).await?;
    where_a_page_can_go(&mut p, &home).await?;
    a_picture_is_of_what_shows(&mut p, &home).await?;
    a_crash_is_only_the_page_s(&mut p, &home).await?;
    chrome_is_killed(&mut p, &home, profile).await?;
    drop(p);
    cookies_go_with_the_run(&bench, &home).await?;
    a_kept_login_survives_a_restart(&bench, &home, profile).await?;
    Ok(json!({
        "picking": picking,
        "driving": driving,
        "cursor": pointer,
        "playwright": playwright,
        "ms": started.elapsed().as_millis() as u64,
    }))
}

/// The comments' steps, in a whole browser tab.
async fn in_a_tab(
    chromium: &Chromium,
    bench: &Bench<'_>,
    home: &str,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    let unseen: Rc<dyn Surface> = bench.page(false);
    let window: WindowHandle<ProbeView> = cx.update(|cx| {
        cx.set_global(chromium.clone());
        open_window(unseen, cx).0
    });
    let hands = |tab: Rc<dyn Surface>| {
        let page = tab.drawn().ok_or("the tab isn't on Chromium")?;
        placed(&page);
        Ok(Box::new(Devtools(page)) as Box<dyn Hands>)
    };
    comments::steps(window, hands, home, cx).await
}

/// Until `page` has stopped loading.
async fn settled(p: &Picker<'_>, step: &str) -> Result<(), String> {
    let deadline = Instant::now() + super::SETTLE_LIMIT;
    while p.web.page().state().loading {
        check(Instant::now() < deadline, step, &"it still loads")?;
        p.ex.timer(LOAD_POLL).await;
    }
    Ok(())
}

/// An agent's script that waited for a page until the agent was told it failed: it doesn't run on the page that comes.
async fn a_script_given_up_never_runs(bench: &Bench<'_>) -> Result<(), String> {
    let page = bench.page(false);
    drop(page.page().eval("window.ran = true"));
    let ran = page.page().eval("window.ran ?? null");
    let ran = within(ran, super::SETTLE_LIMIT, bench.ex).await?;
    check(ran.is_null(), "a_script_given_up_never_runs", &ran)
}

async fn where_a_page_can_go(p: &mut Picker<'_>, home: &str) -> Result<(), String> {
    const STEP: &str = "where_a_page_can_go";
    p.open(home).await?;
    check(
        p.web.page().can_go() == (false, false),
        STEP,
        &"back from the first page",
    )?;
    // A title set after the load, which Chrome tells nobody of.
    p.eval("document.title = 'Later'").await?;
    let deadline = Instant::now() + ANSWER_LIMIT;
    while p.web.page().state().title != "Later" {
        check(Instant::now() < deadline, STEP, &p.web.page().state())?;
        p.ex.timer(LOAD_POLL).await;
    }
    // A link for a new window opens here.
    p.eval(
        "document.body.innerHTML = '<a target=_blank href=/two style=\"position:fixed;inset:0\">two</a>'; 1",
    )
    .await?;
    p.click(50.0, 50.0, NSEventModifierFlags::empty())?;
    let two = format!("{home}two");
    let deadline = Instant::now() + ANSWER_LIMIT;
    while p.web.page().state().url != two || p.web.page().state().loading {
        check(Instant::now() < deadline, STEP, &p.web.page().state())?;
        p.ex.timer(LOAD_POLL).await;
    }
    check(p.web.page().can_go() == (true, false), STEP, &"no way back")?;
    p.web.page().back();
    settled(p, STEP).await?;
    let state = p.web.page().state();
    check(
        state.url == home && p.web.page().can_go() == (false, true),
        STEP,
        &state,
    )?;
    // A file that is no page is none, and the page there stays.
    p.web.page().load("file:///etc/hosts");
    settled(p, STEP).await?;
    let state = p.web.page().state();
    check(state.url == home && state.error.is_none(), STEP, &state)?;
    // Nobody answers there.
    let nobody = format!("http://127.0.0.1:{}/", unused_port()?);
    p.web.page().load(&nobody);
    settled(p, STEP).await?;
    let state = p.web.page().state();
    check(
        state.url == nobody
            && state.error.as_deref() == Some("the page failed to load: connection refused"),
        STEP,
        &state,
    )?;
    let agent = p.eval("navigator.userAgent").await?;
    check(
        !agent.as_str().unwrap_or("Headless").contains("Headless"),
        STEP,
        &agent,
    )
}

async fn a_picture_is_of_what_shows(p: &mut Picker<'_>, home: &str) -> Result<(), String> {
    const STEP: &str = "a_picture_is_of_what_shows";
    p.open(home).await?;
    p.eval(
        "document.body.style = 'margin:0'; document.body.innerHTML = '<div style=\"height:200px;background:red\"></div>\
         <div style=\"height:2000px;background:blue\"></div>'; scrollTo(0, 150); 1",
    )
    .await?;
    let rect = PageRect {
        x: 0.0,
        y: 100.0,
        width: 50.0,
        height: 40.0,
    };
    let size_of = |png: &[u8]| {
        let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap_or_default());
        (side(16), side(20))
    };
    for (zoom, part, whole) in [(1.0, (100, 80), (800, 600)), (2.0, (200, 160), (800, 600))] {
        p.web.page().set_zoom(zoom);
        let shot = p.web.page().screenshot(Some(rect));
        let shot = within(shot, ANSWER_LIMIT, p.ex).await?;
        check(size_of(&shot) == part, STEP, &(zoom, size_of(&shot)))?;
        let shot = within(p.web.page().screenshot(None), ANSWER_LIMIT, p.ex).await?;
        check(size_of(&shot) == whole, STEP, &(zoom, size_of(&shot)))?;
    }
    p.web.page().set_zoom(1.0);
    let off = p
        .web
        .page()
        .screenshot(Some(PageRect { y: 5000.0, ..rect }));
    let off = within(off, ANSWER_LIMIT, p.ex).await;
    check(off.is_err(), STEP, &off.map(|png| png.len()))
}

async fn a_crash_is_only_the_page_s(p: &mut Picker<'_>, home: &str) -> Result<(), String> {
    const STEP: &str = "a_crash_is_only_the_page_s";
    p.open(home).await?;
    let waits = p.web.page().eval("new Promise(() => {})");
    drop(waits);
    let waits = p.web.page().call(
        World::Page,
        "await new Promise(() => {})",
        &serde_json::Map::new(),
    );
    let page = p.web.clone().drawn().ok_or("no Chromium page")?;
    page.input(fuxx_browser::cdp::input::Call {
        method: "Page.crash",
        params: json!({}),
    });
    let answer = within(waits, ANSWER_LIMIT, p.ex).await;
    check(
        answer.as_ref().is_err_and(|e| !e.contains("didn't answer")),
        STEP,
        &answer,
    )?;
    let error = p.web.page().state().error;
    check(
        error.as_deref() == Some("the page crashed: load it again"),
        STEP,
        &error,
    )?;
    p.web.page().reload();
    settled(p, STEP).await?;
    let title = p.eval("document.title").await?;
    check(title.is_string(), STEP, &title)
}

/// Every process with `profile` in what it was started with.
fn processes_of(profile: &Path) -> Vec<String> {
    let mut find = std::process::Command::new("/usr/bin/pgrep");
    find.arg("-f").arg(profile);
    let ran = proc::run(find, None, &RunOptions::plain(Duration::from_secs(5)));
    let (out, _) = ran.success().unwrap_or_default();
    let out = String::from_utf8_lossy(&out);
    out.lines().map(str::to_string).collect()
}

async fn chrome_is_killed(p: &mut Picker<'_>, home: &str, profile: &Path) -> Result<(), String> {
    const STEP: &str = "chrome_is_killed";
    p.open(home).await?;
    let waits = p.web.page().call(
        World::Page,
        "await new Promise(() => {})",
        &serde_json::Map::new(),
    );
    let running = processes_of(profile);
    check(running.len() > 2, STEP, &running)?;
    let mut kill = std::process::Command::new("/bin/kill");
    kill.arg("-9").args(&running);
    let _ = proc::run(kill, None, &RunOptions::plain(Duration::from_secs(5)));
    let answer = within(waits, ANSWER_LIMIT, p.ex).await;
    let state = p.web.page().state();
    check(
        answer.is_err()
            && state.url == home
            && state.error.as_deref() == Some("Chromium stopped: load the page again"),
        STEP,
        &(&answer, &state),
    )?;
    let answer = p.eval("1").await;
    check(
        answer == Err("Chromium stopped: load the page again".into()),
        STEP,
        &answer,
    )?;
    // A new one comes with the next load.
    p.web.page().reload();
    settled(p, STEP).await?;
    let state = p.web.page().state();
    check(state.url == home && state.error.is_none(), STEP, &state)?;
    check(p.eval("1 + 1").await? == json!(2), STEP, &"no script runs")
}

const REMEMBERS: &str =
    "document.cookie = 'login=ada; max-age=3600'; localStorage.login = 'ada'; 1";
const KNOWS: &str = "[document.cookie, localStorage.login ?? null]";

async fn cookies_go_with_the_run(bench: &Bench<'_>, home: &str) -> Result<(), String> {
    const STEP: &str = "cookies_go_with_the_run";
    let mut first = bench.picker(false);
    first.open(home).await?;
    first.eval(REMEMBERS).await?;
    let mut beside = bench.picker(false);
    beside.open(home).await?;
    let known = beside.eval(KNOWS).await?;
    check(known == json!(["login=ada", "ada"]), STEP, &known)?;
    let mut kept = bench.picker(true);
    kept.open(home).await?;
    let known = kept.eval(KNOWS).await?;
    check(known == json!(["", null]), STEP, &known)?;
    drop((first, beside, kept));
    let mut next = bench.picker(false);
    next.open(home).await?;
    let known = next.eval(KNOWS).await?;
    check(known == json!(["", null]), STEP, &known)
}

async fn a_kept_login_survives_a_restart(
    bench: &Bench<'_>,
    home: &str,
    profile: &Path,
) -> Result<(), String> {
    const STEP: &str = "a_kept_login_survives_a_restart";
    let mut kept = bench.picker(true);
    kept.open(home).await?;
    kept.eval(REMEMBERS).await?;
    drop(kept);
    let mut next = bench.picker(true);
    next.open(home).await?;
    let known = next.eval(KNOWS).await?;
    check(known == json!(["login=ada", "ada"]), STEP, &known)?;
    // Deleted once nobody uses it, and a page opened meanwhile begins anew.
    let deleted = bench.chromium.forget_saved_data();
    drop(next);
    let mut after = bench.picker(true);
    after.open(home).await?;
    check(deleted.await.is_ok(), STEP, &"the profile is still there")?;
    let known = after.eval(KNOWS).await?;
    check(known == json!(["", null]), STEP, &known)?;
    drop(after);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !processes_of(profile).is_empty() {
        check(Instant::now() < deadline, STEP, &"a Chrome is left over")?;
        bench.ex.timer(LOAD_POLL).await;
    }
    Ok(())
}
