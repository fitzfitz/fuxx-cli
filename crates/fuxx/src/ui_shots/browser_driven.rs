//! A browser tab whose page asks, and one an agent uses (Browser 2): the strip under its bar. What it answers, and the
//! agent's cursor, are in the page: `fuxx __pane-browser-probe` drives them.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::Entity;

use super::chrome::settle_frames;
use super::*;
use crate::browser_host::provider_agent;
use fuxx_browser::dialog::{Asks, Dialog};
use fuxx_browser::drive::Driver;
use fuxx_browser_ui::tab::BrowserTab;

/// This file, as `file!()` gives it (`registry::AREAS`).
pub(super) const FILE: &str = file!();

/// The files a scene here is made from.
const SOURCES: &[&str] = &[
    "crates/fuxx-browser-ui/src/tab/mod.rs",
    "crates/fuxx-browser-ui/src/tab/bar.rs",
    "crates/fuxx-browser-ui/src/tab/strip.rs",
    "crates/fuxx-browser-ui/src/tab/driven.rs",
    "crates/fuxx-browser/src/drive/driver.rs",
    "crates/fuxx/src/browser_host/commands/mod.rs",
    "crates/fuxx-browser/src/dialog.rs",
    "crates/fuxx-ui/src/components/name_input/mod.rs",
];

const fn scene(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    }
}

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    scene("browser-asks", asks),
    scene("browser-asks-prompt", prompt),
    scene("browser-says", says),
    scene("browser-driven", driven),
    scene("browser-taken", taken),
    scene("browser-typing", typing),
    scene("browser-driven-narrow", narrow),
];

const HOST: &str = "localhost:3000";

const WIDE: f32 = 1240.0;

/// The browser tab with `set` done to it, in both themes, then `check`ed.
fn shoot(
    scene: &str,
    width: f32,
    set: impl Fn(&mut BrowserTab, &mut Context<BrowserTab>) + 'static,
    check: impl Fn(&mut VisualTestAppContext, AnyWindowHandle, &Entity<BrowserTab>) + 'static,
) {
    let dims = size(px(width), px(420.0));
    let (set, check) = (Rc::new(set), Rc::new(check));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let slot: Slot = Default::default();
        let (keep, set, check) = (slot.clone(), set.clone(), check.clone());
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            install_shot(theme, cx);
            let ws = cx.new(|cx| browser_workspace(false, window, cx));
            *keep.borrow_mut() = Some(ws.clone());
            ws.into()
        };
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            let tab = cx.read(|cx| ws.read(cx).focused_browser_tab().cloned());
            let tab = tab.expect("a browser tab");
            cx.update(|cx| tab.update(cx, |tab, cx| set(tab, cx)));
            settle_frames(cx, window);
            check(cx, window, &tab);
            slot.borrow_mut().take();
        };
        let path = shoot_with(scene, slug, &theme, dims, build, act);
        println!("ui-shots: {}", path.display());
    }
}

fn asked(words: &str, asks: Asks, insists: bool) -> Dialog {
    Dialog::new(HOST, words, asks, insists)
}

/// A question longer than its three lines, from a page that keeps asking.
fn asks() {
    let words = format!(
        "Delete this account?\n{}",
        "Its projects, their files and everyone's comments on them go too, and nothing brings them back. ".repeat(4)
    );
    shoot(
        "browser-asks",
        WIDE,
        move |tab, cx| tab.show_asked(Some(asked(&words, Asks::Confirm, true)), cx),
        |_, _, _| {},
    );
}

fn prompt() {
    let text = "Untitled".to_string();
    shoot(
        "browser-asks-prompt",
        WIDE,
        move |tab, cx| {
            let asks = Asks::Prompt { text: text.clone() };
            tab.show_asked(
                Some(asked("What is the new project called?", asks, false)),
                cx,
            );
        },
        |cx, window, tab| {
            // The page had the keyboard, so its question has it now.
            press_keys(cx, window, "M y");
            let typed = cx.read(|cx| tab.read(cx).typed(cx));
            assert_eq!(typed.as_deref(), Some("My"));
        },
    );
}

/// Only OK, for what a page only says.
fn says() {
    shoot(
        "browser-says",
        WIDE,
        |tab, cx| {
            tab.show_asked(
                Some(asked("Your changes are saved.", Asks::Alert, false)),
                cx,
            )
        },
        |_, _, _| {},
    );
}

/// Claude uses the page, and then `more` happens.
fn used(more: fn(&mut Driver, Instant)) -> impl Fn(&mut BrowserTab, &mut Context<BrowserTab>) {
    move |tab, cx| {
        let claude = provider_agent(1, "claude", true);
        let who = claude.who.clone();
        tab.meet_agent(claude);
        let now = Instant::now();
        tab.driver(|d| d.step(who, now), cx);
        tab.driver(|d| more(d, now), cx);
    }
}

/// Claude's next step is held: as asked by the end of the scene, so that it still is however long the picture takes.
fn held(d: &mut Driver, now: Instant) {
    let later = now + Duration::from_secs(60);
    d.may(
        &provider_agent(1, "claude", true).who,
        later,
        Some(later),
        later,
    );
}

fn driven() {
    shoot("browser-driven", WIDE, used(|_, _| {}), |_, _, _| {});
}

fn taken() {
    let take = |d: &mut Driver, now| {
        d.take();
        held(d, now);
    };
    shoot("browser-taken", WIDE, used(take), |_, _, _| {});
}

fn typing() {
    shoot("browser-typing", WIDE, used(held), |_, _, _| {});
}

/// A pane of 300 points, with the longest words.
fn narrow() {
    let take = |d: &mut Driver, now| {
        d.take();
        held(d, now);
    };
    shoot("browser-driven-narrow", 880.0, used(take), |_, _, _| {});
}
