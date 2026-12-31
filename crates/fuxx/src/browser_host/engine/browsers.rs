//! Which Chrome Chromium is, as Settings lists it: those found on this Mac, and the one that is downloaded. Must not: look
//! for them; the list is as the last look had it.

use gpui::App;

use super::{EngineHost, TESTING, downloads};
use crate::settings_file;
use fuxx_browser::getting::is_due;
use fuxx_browser_ui::settings::CHROMIUM_APP_KEY;

/// A browser Settings lists.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Browser {
    pub label: String,
    pub chosen: bool,
    /// Its program; none for the one that isn't downloaded yet.
    path: Option<String>,
    /// Too old to be chosen.
    old: bool,
}

/// Those found, and the one that can be downloaded; empty while tabs aren't on Chromium.
pub(crate) fn browsers(cx: &App) -> Vec<Browser> {
    let Some(host) = cx.try_global::<EngineHost>() else {
        return Vec::new();
    };
    let Some(used) = &host.used else {
        return Vec::new();
    };
    let mut all: Vec<Browser> = host
        .found
        .iter()
        .map(|f| {
            let major = f.version.split('.').next().unwrap_or_default();
            let old = if f.old { " (too old)" } else { "" };
            Browser {
                label: format!("{} {major}{old}", f.name),
                chosen: f.path == used.path,
                path: Some(f.path.clone()),
                old: f.old,
            }
        })
        .collect();
    if !host.found.iter().any(|f| f.name == TESTING) {
        all.push(Browser {
            label: TESTING.to_string(),
            chosen: false,
            path: None,
            old: false,
        });
    }
    all
}

/// Number `at` of `browsers` was clicked.
pub(crate) fn pick_browser(at: usize, cx: &mut App) {
    match browsers(cx).into_iter().nth(at) {
        Some(Browser { chosen, old, .. }) if chosen || old => {}
        Some(Browser {
            path: Some(path), ..
        }) => settings_file::apply(cx, CHROMIUM_APP_KEY, &[path]),
        Some(_) => update(cx),
        None => {}
    }
}

/// Whether the downloaded Chrome is in use and a newer major version of it is out.
pub(crate) fn update_due(cx: &App) -> bool {
    let Some(host) = cx.try_global::<EngineHost>() else {
        return false;
    };
    let used = host.used.as_ref().filter(|f| f.name == TESTING);
    used.zip(host.newest.as_ref())
        .is_some_and(|(used, newest)| is_due(&used.version, newest))
}

/// Download the newest Chrome for Testing, to use from then on.
pub(crate) fn update(cx: &mut App) {
    cx.global_mut::<EngineHost>().wants_own = true;
    downloads(cx);
}
