//! Chromium for fuxx's browser tabs (Browser 3, design 2026-12-10 §6): offered once, got by a plugin when you want it, and
//! put where new tabs find it (`Chromium`, a global) once a Chrome is there. One for all of fuxx, whichever tab or Settings
//! asks: the choice is two lines of the settings file, and what is done about it follows from those. What it says is
//! `EngineBar`. `job` runs the plugin's helper, `browsers` is
//! the list in Settings.
//! Must not: start a download nobody pressed for, or take a page from the tab that has it.

mod browsers;
mod job;

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use futures::StreamExt;
use futures::channel::oneshot;
use gpui::{App, Global};

use fuxx_browser::getting::{Failed, Finds, Found, Line, Ready};
use fuxx_browser_ui::chromium::{Chromium, Setup};
use fuxx_browser_ui::settings::{BrowserSettings, CHROMIUM_APP_KEY, ENGINE_KEY, EngineChoice};
use fuxx_browser_ui::tab::{Button, EngineBar, Getting};
use fuxx_browser_ui::webkit::NativeWindow;
use fuxx_plugins::fetch::Curl;
use fuxx_plugins::source::Repo;
use fuxx_ui::settings::Setting;

use crate::appearance::Appearance;
use crate::plugins::{self, EnginePlugin, FIRST_CHECK, Plugins};
use crate::settings_file;
pub(crate) use browsers::{browsers, pick_browser, update, update_due};
use job::Job;

/// The plugin that brings it: fuxx's own.
const PLUGIN: &str = "chromium";
const REPO: &str = "fuxx-dev/fuxx-chromium";
/// Chromium's cookies and logins, in the plugin's data.
const PROFILE: &str = "profile";
/// The name of the one it downloads.
const TESTING: &str = "Chrome for Testing";
/// Between looks at whether another plugin is still being installed.
const PLUGINS_BUSY: Duration = Duration::from_millis(200);

/// What is known and under way.
#[derive(Default)]
struct EngineHost {
    /// The settings as last acted on.
    engine: Option<EngineChoice>,
    app: Option<PathBuf>,
    /// Whether the plugin was there then.
    plugin: bool,
    /// Kept once made, whatever the engine is now: tabs may still be on it, and two Chromes can't have one profile.
    chromium: Option<Chromium>,
    found: Vec<Found>,
    /// The one in use.
    used: Option<Found>,
    newest: Option<String>,
    /// It is the downloaded one that is wanted, whatever else there is.
    wants_own: bool,
    job: Option<Job>,
    /// Closed once the last download, or the removal of its part, is over.
    ended: Option<Receiver<()>>,
    /// Goes up with each thing begun or given up: an answer to an older one says nothing.
    turn: u64,
}

impl Global for EngineHost {}

/// As fuxx starts, before its window: whether there is a Chrome is looked at, and nothing is downloaded.
pub(crate) fn start(cx: &mut App) {
    let settings = BrowserSettings::get(cx).clone();
    let host = EngineHost {
        engine: settings.engine,
        app: settings.browser,
        plugin: helper(cx).is_some(),
        ..EngineHost::default()
    };
    let first = !cx.has_global::<EngineHost>();
    cx.set_global(host);
    cx.set_global(EngineBar::default());
    if first {
        cx.observe_global::<BrowserSettings>(settings_changed)
            .detach();
        cx.observe_global::<Plugins>(plugins_changed).detach();
    }
    match settings.engine {
        None => bar(cx, |bar| bar.shows = Some(Getting::Offer)),
        Some(EngineChoice::WebKit) => {}
        Some(EngineChoice::Chromium) => look(false, cx),
    }
}

/// A button of the bar, wherever it was pressed.
pub(crate) fn press(button: Button, cx: &mut App) {
    let in_use = cx.global::<EngineBar>().in_use;
    match button {
        Button::Enable => choose(EngineChoice::Chromium, cx),
        Button::Cancel if in_use => {
            halts(cx);
            bar(cx, |bar| bar.shows = None);
        }
        Button::KeepWebKit | Button::Cancel => choose(EngineChoice::WebKit, cx),
        Button::TryAgain | Button::Download if cx.global::<EngineHost>().wants_own => downloads(cx),
        Button::TryAgain | Button::Download => look(true, cx),
        // The tab's own.
        Button::Reload => {}
    }
}

/// A browser tab is about to be made: is the Chrome it would be on still there?
pub(crate) fn before_a_tab(cx: &mut App) {
    let Some(chromium) = cx.try_global::<Chromium>() else {
        return;
    };
    let Setup { helper, chrome, .. } = chromium.setup();
    if !chrome.is_file() || !helper.is_file() {
        look(false, cx);
    }
}

/// Plugin `id` is about to be uninstalled: its Chrome ends, with it the pages on it, and tabs are WebKit's. What closes
/// once nothing writes in its folders any more.
pub(crate) fn engine_goes(id: &str, cx: &mut App) -> Vec<Receiver<()>> {
    if id != PLUGIN || !cx.has_global::<EngineHost>() {
        return Vec::new();
    }
    // Acted on here, so that the change finds nothing left to do.
    leave_chromium(cx);
    let host = cx.global_mut::<EngineHost>();
    host.engine = Some(EngineChoice::WebKit);
    host.app = None;
    let stopped = host.chromium.take().and_then(|c| c.stop());
    let ends = [stopped, host.ended.take()];
    settings_file::apply(cx, CHROMIUM_APP_KEY, &[]);
    choose(EngineChoice::WebKit, cx);
    ends.into_iter().flatten().collect()
}

/// Delete what Chromium's pages saved, whatever the engine is now; none when there is nothing. The answer comes once it is
/// done.
pub(super) fn forget_saved_data(cx: &App) -> Option<oneshot::Receiver<()>> {
    let host = cx.try_global::<EngineHost>()?;
    let chromium = host.chromium.clone().or_else(|| {
        let profile = data(cx)?.join(PROFILE);
        profile.exists().then(|| {
            // Never run: only its profile counts.
            let setup = Setup {
                helper: PathBuf::new(),
                chrome: PathBuf::new(),
                profile,
                scale: 1.0,
            };
            Chromium::new(setup, cx.foreground_executor())
        })
    });
    Some(chromium?.forget_saved_data())
}

fn choose(engine: EngineChoice, cx: &mut App) {
    settings_file::apply(cx, ENGINE_KEY, &[engine.value().to_string()]);
}

/// The settings file says something else, by a button here, a click in Settings, or by hand.
fn settings_changed(cx: &mut App) {
    let settings = BrowserSettings::get(cx).clone();
    let Some(host) = cx.try_global::<EngineHost>() else {
        return;
    };
    let (engine, app) = (host.engine != settings.engine, host.app != settings.browser);
    if !engine && !app {
        return;
    }
    let host = cx.global_mut::<EngineHost>();
    host.engine = settings.engine;
    host.app = settings.browser;
    match settings.engine {
        // Chosen just now: that is the yes to a download too.
        Some(EngineChoice::Chromium) => look(engine, cx),
        Some(EngineChoice::WebKit) if engine => leave_chromium(cx),
        None if engine => {
            leave_chromium(cx);
            bar(cx, |bar| bar.shows = Some(Getting::Offer));
        }
        _ => {}
    }
}

/// The plugin came, went, or was turned on or off.
fn plugins_changed(cx: &mut App) {
    if !cx.has_global::<EngineHost>() {
        return;
    }
    let has = helper(cx).is_some();
    let host = cx.global_mut::<EngineHost>();
    let had = std::mem::replace(&mut host.plugin, has);
    let chosen = host.engine == Some(EngineChoice::Chromium);
    if had == has || !chosen {
        return;
    }
    if has {
        let asked = cx.global::<EngineBar>().shows == Some(Getting::Plugin);
        look(asked, cx);
    } else {
        choose(EngineChoice::WebKit, cx);
    }
}

fn data(cx: &App) -> Option<PathBuf> {
    let folders = cx.global::<Appearance>().plugin_folders.as_ref()?;
    Some(folders.data_of(PLUGIN))
}

/// The plugin's program, while it is installed (from where fuxx has it, not another of that name) and on.
fn helper(cx: &App) -> Option<PathBuf> {
    let folders = cx.global::<Appearance>().plugin_folders.as_ref()?;
    let records = &cx.try_global::<Plugins>()?.records;
    let record = records.iter().find(|r| r.id == PLUGIN && r.enabled)?;
    let engine = record.engine.as_ref()?;
    let ours = record.repo.eq_ignore_ascii_case(REPO);
    ours.then(|| folders.plugin(PLUGIN).join(engine))
}

/// Change what is said, everywhere.
fn bar(cx: &mut App, change: impl FnOnce(&mut EngineBar)) {
    let mut bar = cx.global::<EngineBar>().clone();
    change(&mut bar);
    if bar != *cx.global::<EngineBar>() {
        cx.set_global(bar);
        cx.refresh_windows();
    }
}

fn next_turn(cx: &mut App) -> u64 {
    let host = cx.global_mut::<EngineHost>();
    host.turn += 1;
    host.turn
}

fn is_turn(turn: u64, cx: &App) -> bool {
    cx.try_global::<EngineHost>()
        .is_some_and(|host| host.turn == turn)
}

/// Which Chrome is there? Without one it is downloaded if that was asked for (`gets`), the plugin first.
fn look(gets: bool, cx: &mut App) {
    let turn = next_turn(cx);
    cx.global_mut::<EngineHost>().job = None;
    let (Some(helper), Some(data)) = (helper(cx), data(cx)) else {
        return if gets {
            installs(turn, cx)
        } else {
            none_there(cx)
        };
    };
    bar(cx, |bar| {
        bar.looks = !gets;
        if gets && !matches!(bar.shows, Some(Getting::Chrome { .. })) {
            bar.shows = Some(Getting::Plugin);
        }
    });
    let found = cx
        .background_executor()
        .spawn(async move { job::find(&helper, &data) });
    cx.spawn(async move |cx| {
        let found = found.await.unwrap_or_default();
        cx.update(|cx| {
            if is_turn(turn, cx) {
                finds(Finds { found }, gets, cx);
            }
        });
    })
    .detach();
}

fn finds(Finds { found }: Finds, gets: bool, cx: &mut App) {
    let own = data(cx).unwrap_or_default();
    let used = chosen(&found, cx.global::<EngineHost>().app.as_deref(), &own).cloned();
    cx.global_mut::<EngineHost>().found = found;
    match used {
        Some(found) => use_it(found, &own, cx),
        None if gets => downloads(cx),
        None => none_there(cx),
    }
}

/// The one `app` names, or the first; the downloaded one is meant by any version of it in `data`.
fn chosen<'a>(found: &'a [Found], app: Option<&Path>, data: &Path) -> Option<&'a Found> {
    let mut usable = found.iter().filter(|f| !f.old);
    let Some(app) = app else {
        return usable.next();
    };
    let own = |path: &Path| path.starts_with(data);
    usable.find(|f| {
        let path = Path::new(&f.path);
        path == app || (own(path) && own(app))
    })
}

/// New tabs are on `found`.
fn use_it(found: Found, data: &Path, cx: &mut App) {
    let Some(helper) = helper(cx) else {
        return none_there(cx);
    };
    let scale = cx
        .try_global::<NativeWindow>()
        .and_then(NativeWindow::scale);
    let setup = Setup {
        helper: helper.clone(),
        chrome: PathBuf::from(&found.path),
        profile: data.join(PROFILE),
        // Before the window is there: as every Mac's own screen.
        scale: scale.unwrap_or(2.0),
    };
    let executor = cx.foreground_executor().clone();
    let host = cx.global_mut::<EngineHost>();
    let chromium = match &host.chromium {
        Some(chromium) => {
            chromium.runs_next(setup);
            chromium.clone()
        }
        None => Chromium::new(setup, &executor),
    };
    host.chromium = Some(chromium.clone());
    host.wants_own = false;
    let asks = found.name == TESTING && host.newest.is_none();
    host.used = Some(found);
    cx.set_global(chromium);
    bar(cx, |bar| {
        *bar = EngineBar {
            in_use: true,
            ..EngineBar::default()
        }
    });
    if asks {
        asks_newest(helper, cx);
    }
}

/// Chromium is chosen, and there is none.
fn none_there(cx: &mut App) {
    off_chromium(cx);
    bar(cx, |bar| {
        *bar = EngineBar {
            shows: Some(Getting::NotYet),
            ..EngineBar::default()
        }
    });
}

/// New tabs aren't on it; those that are stay.
fn off_chromium(cx: &mut App) {
    cx.global_mut::<EngineHost>().used = None;
    if cx.has_global::<Chromium>() {
        cx.remove_global::<Chromium>();
    }
}

/// WebKit is chosen: what was under way is over, and leaves nothing.
fn leave_chromium(cx: &mut App) {
    halts(cx);
    off_chromium(cx);
    bar(cx, |bar| *bar = EngineBar::default());
}

/// What is under way is given up, and its part removed.
fn halts(cx: &mut App) {
    next_turn(cx);
    let data = data(cx);
    let host = cx.global_mut::<EngineHost>();
    host.wants_own = false;
    host.job = None;
    if let Some(data) = data {
        host.ended = Some(job::forget_part(data, host.ended.take()));
    }
}

/// The plugin, from GitHub; `plugins_changed` goes on once it is there.
fn installs(turn: u64, cx: &mut App) {
    bar(cx, |bar| {
        bar.looks = false;
        bar.shows = Some(Getting::Plugin);
    });
    cx.spawn(async move |cx| {
        // Another may be on its way, or fuxx still cleans up.
        while cx.update(|cx| is_turn(turn, cx) && !plugins::can_start(cx.global::<Plugins>())) {
            cx.background_executor().timer(PLUGINS_BUSY).await;
        }
        cx.update(|cx| {
            if is_turn(turn, cx) {
                installs_now(turn, cx);
            }
        });
    })
    .detach();
}

fn installs_now(turn: u64, cx: &mut App) {
    let records = &cx.global::<Plugins>().records;
    if records.iter().any(|r| r.id == PLUGIN && !r.enabled) {
        return plugins::set_enabled(PLUGIN, true, cx);
    }
    let (owner, name) = REPO.split_once('/').expect("a repo's name");
    let plugin = EnginePlugin {
        id: PLUGIN,
        repo: Repo {
            owner: owner.into(),
            name: name.into(),
        },
    };
    let failed = move |done: Result<(), String>, cx: &mut App| {
        if let Err(why) = done
            && is_turn(turn, cx)
        {
            bar(cx, |bar| bar.shows = Some(Getting::PluginFailed(why)));
        }
    };
    plugins::install_engine(Curl, plugin, move |cx| is_turn(turn, cx), failed, cx);
}

/// A Chrome, from Google; the pages there are stay where they are meanwhile.
fn downloads(cx: &mut App) {
    let turn = next_turn(cx);
    let (Some(helper), Some(data)) = (helper(cx), data(cx)) else {
        return installs(turn, cx);
    };
    bar(cx, |bar| {
        bar.looks = false;
        bar.shows = Some(Getting::Plugin);
    });
    let host = cx.global_mut::<EngineHost>();
    host.job = None;
    let Some((job, mut heard, ended)) = Job::start(helper, data, host.ended.take()) else {
        return failed(Failed::WontStart, cx);
    };
    host.job = Some(job);
    host.ended = Some(ended);
    cx.spawn(async move |cx| {
        while let Some(line) = heard.next().await {
            let ours = cx.update(|cx| {
                let ours = is_turn(turn, cx);
                if ours {
                    hears(line, cx);
                }
                ours
            });
            if !ours {
                return;
            }
        }
    })
    .detach();
}

fn hears(line: Line, cx: &mut App) {
    match line {
        Line::At { at, of } => bar(cx, |bar| bar.shows = Some(Getting::Chrome { at, of })),
        Line::Failed { failed: why } => failed(why, cx),
        Line::Ready { ready } => got(ready, cx),
    }
}

fn failed(why: Failed, cx: &mut App) {
    cx.global_mut::<EngineHost>().job = None;
    bar(cx, |bar| bar.shows = Some(Getting::ChromeFailed(why)));
}

fn got(ready: Ready, cx: &mut App) {
    let host = cx.global_mut::<EngineHost>();
    host.newest = None;
    // Another was chosen until now, or would be found first.
    if host.wants_own || host.app.is_some() {
        host.app = Some(PathBuf::from(&ready.path));
        settings_file::apply(cx, CHROMIUM_APP_KEY, &[ready.path]);
    }
    look(false, cx);
}

/// Once a launch, when plugins are asked about too: is there a newer one? It is only said in Settings.
fn asks_newest(helper: PathBuf, cx: &mut App) {
    let executor = cx.background_executor().clone();
    cx.spawn(async move |cx| {
        executor.timer(FIRST_CHECK).await;
        let newest = executor.spawn(async move { job::newest(&helper) }).await;
        cx.update(|cx| {
            if let Some(newest) = newest
                && cx.has_global::<EngineHost>()
            {
                cx.global_mut::<EngineHost>().newest = Some(newest);
                cx.refresh_windows();
            }
        });
    })
    .detach();
}

/// As if these were found and the first is in use, a newer one of it out (the UI screenshots).
#[cfg(feature = "ui-shots")]
pub(crate) fn shown_as(found: Vec<Found>, newest: Option<&str>, cx: &mut App) {
    cx.set_global(EngineHost {
        used: found.first().cloned(),
        found,
        newest: newest.map(str::to_string),
        ..EngineHost::default()
    });
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
