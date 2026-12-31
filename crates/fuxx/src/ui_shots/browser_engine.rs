//! What fuxx says of Chromium (Browser 3): its bar above a page, and the engine in Settings. The states come from
//! `browser_host::engine`, whose own tests get there; nothing is downloaded here.

use std::rc::Rc;

use gpui::Entity;

use super::browser_driven::shoot;
use super::overlays::open_preferences_on;
use super::*;
use crate::browser_host::engine;
use crate::preferences::Section;
use fuxx_browser::getting::{Failed, Found};
use fuxx_browser_ui::settings::{BrowserSettings, EngineChoice};
use fuxx_browser_ui::tab::{EngineBar, Getting};

/// This file, as `file!()` gives it (`registry::AREAS`).
pub(super) const FILE: &str = file!();

/// The files a scene here is made from.
const SOURCES: &[&str] = &[
    "crates/fuxx-browser-ui/src/tab/mod.rs",
    "crates/fuxx-browser-ui/src/tab/bar.rs",
    "crates/fuxx-browser-ui/src/tab/engine_bar.rs",
    "crates/fuxx-browser-ui/src/tab/strip.rs",
    "crates/fuxx-browser/src/getting.rs",
];

const SETTINGS_SOURCES: &[&str] = &[
    "crates/fuxx-browser-ui/src/settings.rs",
    "crates/fuxx-browser-ui/src/tab/engine_bar.rs",
    "crates/fuxx-browser/src/getting.rs",
    "crates/fuxx-ui/src/components/select.rs",
    "crates/fuxx/src/browser_host/engine/mod.rs",
    "crates/fuxx/src/preferences/engine_rows.rs",
    "crates/fuxx/src/preferences/font_menu.rs",
    "crates/fuxx/src/preferences/own_rows.rs",
    "crates/fuxx/src/preferences/pages.rs",
    "crates/fuxx/src/preferences/rows.rs",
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
    scene("browser-offer", || {
        says("browser-offer", WIDE, Getting::Offer)
    }),
    scene("browser-downloading", || {
        says("browser-downloading", WIDE, HALF)
    }),
    scene("browser-download-failed", || {
        let failed = Failed::Lost {
            at: 84_000_000,
            of: Some(202_000_000),
        };
        says(
            "browser-download-failed",
            WIDE,
            Getting::ChromeFailed(failed),
        )
    }),
    scene("browser-no-room", || {
        let failed = Failed::NoRoom { free: 600_000_000 };
        says("browser-no-room", WIDE, Getting::ChromeFailed(failed))
    }),
    scene("browser-offer-narrow", || {
        says("browser-offer-narrow", NARROW, Getting::Offer)
    }),
    Scene {
        sources: SETTINGS_SOURCES,
        ..scene("settings-browser-engine", settings)
    },
];

const WIDE: f32 = 1240.0;
/// A pane of 300 points.
const NARROW: f32 = 880.0;

const HALF: Getting = Getting::Chrome {
    at: 84_000_000,
    of: 202_000_000,
};

fn says(scene: &str, width: f32, getting: Getting) {
    shoot(
        scene,
        width,
        move |_, cx| {
            cx.set_global(EngineBar {
                shows: Some(getting.clone()),
                ..EngineBar::default()
            });
            cx.notify();
        },
        |_, _, _| {},
    );
}

/// On Google Chrome while Chrome for Testing downloads; on that, with a newer one out and the list open.
fn settings() {
    let found = |name: &str, version: &str| Found {
        name: name.into(),
        path: format!("/{name}"),
        version: version.into(),
        old: version.starts_with("12"),
    };
    let google = found("Google Chrome", "159.0.8154.113");
    let old = found("Microsoft Edge", "120.0.1.1");
    let own = found("Chrome for Testing", "159.0.8154.112");
    let cases = [
        ("downloading", vec![google.clone(), old.clone()], Some(HALF)),
        ("update", vec![own, google, old], None),
    ];
    for (case, found, shows) in cases {
        let (found, shows) = (Rc::new(found), Rc::new(shows));
        for &(slug, name) in shot_themes() {
            let theme = shot_theme(name);
            let slot: Slot = Default::default();
            let keep = slot.clone();
            let build = move |window: &mut Window, cx: &mut App| -> AnyView {
                install_shot(theme, cx);
                let ws = cx.new(|cx| browser_workspace(false, window, cx));
                *keep.borrow_mut() = Some(ws.clone());
                ws.into()
            };
            let (found, shows) = (found.clone(), shows.clone());
            let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws: Entity<Workspace> = slotted(&slot);
                let newest = shows.is_none().then_some("160.0.1.1");
                cx.update(|cx| {
                    engine::shown_as(found.to_vec(), newest, cx);
                    adjust(cx, |b: &mut BrowserSettings| {
                        b.engine = Some(EngineChoice::Chromium)
                    });
                    cx.set_global(EngineBar {
                        shows: (*shows).clone(),
                        in_use: true,
                        looks: false,
                    });
                });
                open_preferences_on(cx, window, &ws, Section::Browser, true);
                if shows.is_none() {
                    let panel = cx.read(|cx| ws.read(cx).preferences_panel().cloned());
                    let panel = panel.expect("Preferences open");
                    cx.update(|cx| panel.update(cx, |panel, cx| panel.show_browsers(cx)));
                    settle(cx, window);
                }
                slot.borrow_mut().take();
            };
            let dims = size(px(1100.0), px(760.0));
            let path = shoot_with(
                "settings-browser-engine",
                &format!("{case}-{slug}"),
                &theme,
                dims,
                build,
                act,
            );
            println!("ui-shots: {}", path.display());
        }
    }
}
