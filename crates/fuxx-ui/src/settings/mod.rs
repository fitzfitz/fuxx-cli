//! The one door for settings (Arch 3d): a feature reads its own keys into its own global (`Setting`), and the app
//! lists every feature's in one `SettingsList`, which reads the settings file's lines and sets what changed. It lives
//! in the kit because the kit has settings of its own (`kit_settings`). Must not: read the settings file (the app
//! does), name an app feature, or wake anything when nothing changed.

use fuxx_base::config::Entry;
use gpui::{App, Global};

use crate::components::cursor_prefs::CursorPrefs;
use crate::components::festive::Festive;
use crate::platform::reduce_motion::Motion;
use crate::platform::sounds::SoundPrefs;

pub mod row;

/// A feature's settings: a global the feature's own views read.
pub trait Setting: Global + Clone + PartialEq {
    /// The settings-file keys it reads: no two settings read the same one. One that ends in `.` is a prefix.
    const KEYS: &'static [&'static str];

    /// Itself from the file's lines, and a warning per value that can't be read. The last valid line wins.
    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>);

    /// It was just set, for the first time or because it changed (every setting of the same load is set by now):
    /// tell what GPUI doesn't draw.
    fn applied(&self, _cx: &mut App) {}

    /// The settings in use. The app loads them before any view exists; the kit's own also answer before that, with
    /// their defaults.
    fn get(cx: &App) -> &Self {
        cx.global::<Self>()
    }
}

/// Goes up each time any setting changed. For a view that keeps something made from many features' settings; one that
/// only draws needs nothing (`changed` redraws every window), and one with work to do watches its own settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettingsRevision(pub u64);

impl Global for SettingsRevision {}

/// The settings of many features, read together.
#[derive(Default)]
pub struct SettingsList(Vec<Reader>);

/// A setting as read, and its warnings.
type Read = (Box<dyn Held>, Vec<String>);

struct Reader {
    keys: &'static [&'static str],
    read: fn(&[Entry]) -> Read,
}

impl SettingsList {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `S`, read after those already here.
    pub fn with<S: Setting>(mut self) -> Self {
        self.0.push(Reader {
            keys: S::KEYS,
            read: |entries| {
                let (value, warnings) = S::from_entries(entries);
                (Box::new(value), warnings)
            },
        });
        self
    }

    /// Adds `other`'s settings after these.
    pub fn extend(mut self, other: SettingsList) -> Self {
        self.0.extend(other.0);
        self
    }

    /// Every key its settings read.
    pub fn keys(&self) -> Vec<&'static str> {
        self.0.iter().flat_map(|r| r.keys).copied().collect()
    }

    /// Every setting from the file's lines, not in use yet.
    pub fn read(&self, entries: &[Entry]) -> Loaded {
        let mut loaded = Loaded::default();
        for reader in &self.0 {
            let (value, warnings) = (reader.read)(entries);
            loaded.values.push(value);
            loaded.warnings.extend(warnings);
        }
        loaded
    }
}

/// Settings read but not in use yet.
#[derive(Default)]
pub struct Loaded {
    values: Vec<Box<dyn Held>>,
    warnings: Vec<String>,
}

impl Loaded {
    /// A line per value that couldn't be read, setting by setting.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Puts them in use: those that changed are all set, then each of them is `applied`. Whether any changed; the caller
    /// says so to the views (`changed`) once everything it loads is set.
    pub fn install(self, cx: &mut App) -> bool {
        let mut fresh = self.values;
        fresh.retain(|value| value.set(cx));
        for value in &fresh {
            value.applied(cx);
        }
        !fresh.is_empty()
    }
}

/// A read setting, whichever it is.
trait Held {
    fn set(&self, cx: &mut App) -> bool;
    fn applied(&self, cx: &mut App);
}

impl<S: Setting> Held for S {
    fn set(&self, cx: &mut App) -> bool {
        set_changed(cx, self.clone())
    }

    fn applied(&self, cx: &mut App) {
        Setting::applied(self, cx);
    }
}

/// The settings the kit owns.
pub fn kit_settings() -> SettingsList {
    SettingsList::new()
        .with::<Festive>()
        .with::<CursorPrefs>()
        .with::<Motion>()
        .with::<SoundPrefs>()
}

/// Sets `value` as its global unless it is that already; whether it was set.
pub fn set_changed<G: Global + PartialEq>(cx: &mut App, value: G) -> bool {
    if cx.try_global::<G>() == Some(&value) {
        return false;
    }
    cx.set_global(value);
    true
}

/// Some setting changed: every window redraws once, and `SettingsRevision` goes up.
pub fn changed(cx: &mut App) {
    cx.default_global::<SettingsRevision>().0 += 1;
    cx.refresh_windows();
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
