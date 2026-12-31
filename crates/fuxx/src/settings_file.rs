//! fuxx's settings file (Arch 3d): where it is, reading it into every feature's settings, and changing one line of it.
//! The app's list of settings is here too, a line per feature. Must not: name a key, or know what a setting means.

use std::path::{Path, PathBuf};

use fuxx_base::config::{self, Entry};
use fuxx_ui::settings::row::{ON, RowControl, SettingRow};
use fuxx_ui::settings::{SettingsList, changed, kit_settings, set_changed};
use fuxx_ui::theme::set_theme;
use fuxx_ui::typeface::Typeface;
use gpui::{App, Global};

use crate::appearance;

/// Every setting there is but the font (`typeface`) and the themes (`appearance`): the kit's, then each feature's.
pub fn app_settings() -> SettingsList {
    kit_settings()
        .with::<crate::agent_settings::AgentSettings>()
        .with::<crate::agent_settings::PresetSettings>()
        .with::<fuxx_browser_ui::settings::BrowserSettings>()
        .with::<fuxx_terminal_ui::settings::TerminalSettings>()
        .with::<crate::file_tab::FileSettings>()
        .with::<crate::session_settings::SessionSettings>()
        .with::<crate::scripting_state::ScriptingSettings>()
        .with::<crate::window_settings::WindowSettings>()
        .with::<crate::update_settings::UpdateSettings>()
        .with::<crate::usage_ping::UsagePingSettings>()
        .with::<crate::temp_files::TempFilesSettings>()
        .with::<crate::plugins::PluginSettings>()
}

/// Where the settings file is (none without `$HOME`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsFile(Option<PathBuf>);

impl Global for SettingsFile {}

impl SettingsFile {
    pub fn path(cx: &App) -> Option<PathBuf> {
        cx.try_global::<Self>().and_then(|f| f.0.clone())
    }
}

/// An environment variable as a path; unset or empty counts as absent.
fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Reads the settings file and puts it in use: at launch before any view exists, and after every change (`reload`).
/// What didn't change is left alone. Never fails: anything missing or unreadable falls back to the defaults.
pub fn load(cx: &mut App) {
    load_from(cx, fuxx_base::paths::home(), env_path("XDG_CONFIG_HOME"));
}

/// Every setting as it is before anyone changed one: for a self-test that draws fuxx's own views.
#[cfg(debug_assertions)]
pub fn load_defaults(cx: &mut App) {
    load_from(cx, None, None);
}

/// `load`, with `home` and `xdg` for `$HOME` and `$XDG_CONFIG_HOME`.
fn load_from(cx: &mut App, home: Option<PathBuf>, xdg: Option<PathBuf>) {
    let read_file = |p: &Path| std::fs::read_to_string(p).ok();
    let path = home
        .as_deref()
        .map(|h| config::settings_path(h, xdg.as_deref()));
    let (entries, note): (Vec<Entry>, String) = match &path {
        Some(path) => {
            let found = if read_file(path).is_some() {
                "found"
            } else {
                "not found"
            };
            (
                config::load(std::slice::from_ref(path), &read_file),
                format!("{} ({found})", path.display()),
            )
        }
        None => {
            eprintln!("[fuxx] config: $HOME is unset; using the defaults");
            (vec![], "none ($HOME unset)".to_string())
        }
    };
    let (look, theme) = appearance::read(cx, &entries, home.as_deref(), xdg.as_deref());
    let typeface = Typeface::read(cx, &entries);
    eprintln!(
        "[fuxx] config: {note}, font {} {}pt, theme {}",
        typeface.font.family,
        typeface.size,
        look.theme_name.as_deref().unwrap_or("default")
    );
    let settings = app_settings().read(&entries);
    for warning in settings.warnings() {
        eprintln!("[fuxx] config: {warning}");
    }
    // Everything is set before a view hears of any of it.
    set_changed(cx, SettingsFile(path));
    set_theme(cx, theme);
    let font_new = set_changed(cx, typeface);
    let looks_new = set_changed(cx, look) || font_new;
    if settings.install(cx) || looks_new {
        changed(cx);
    }
}

/// Reads the settings file again.
pub fn reload(cx: &mut App) {
    #[cfg(any(test, feature = "ui-shots"))]
    if let Some(dir) = cx.try_global::<ShotsHome>().map(|h| h.0.clone()) {
        return load_from(cx, Some(dir.clone()), Some(dir));
    }
    load(cx);
}

/// Change one setting: rewrite only its lines in the settings file, then read it again so every
/// view picks it up. On any failure, log one line and keep the current look.
pub fn apply(cx: &mut App, key: &str, values: &[String]) {
    let Some(path) = SettingsFile::path(cx) else {
        eprintln!("[fuxx] preferences: $HOME is unset, so there is no settings file to change");
        return;
    };
    if let Err(err) = write_setting(&path, key, values) {
        eprintln!("[fuxx] preferences: {err}");
        return;
    }
    reload(cx);
}

/// Sets `row` to `option` by hand, as a click on the settings page does.
pub fn choose(cx: &mut App, row: &SettingRow, option: usize) {
    apply(cx, row.key, &row.lines(option));
    if let RowControl::Switch(switch) = row.control {
        (switch.turned)(option == ON, cx);
    }
}

/// Rewrite only `key`'s lines in the settings file at `path` (created if missing).
pub fn write_setting(path: &Path, key: &str, values: &[String]) -> Result<(), String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        // Writing anyway would replace the user's file with only this one setting.
        Err(err) => return Err(format!("could not read {}: {err}", path.display())),
    };
    let text = config::set_key(&text, key, values);
    config::write_atomic(path, &text)
        .map_err(|err| format!("could not write {}: {err}", path.display()))
}

/// The screenshots and tests: while set, a reload reads the settings and themes from this folder (as
/// both `HOME` and `XDG_CONFIG_HOME`), never your own.
#[cfg(any(test, feature = "ui-shots"))]
pub struct ShotsHome(pub PathBuf);

#[cfg(any(test, feature = "ui-shots"))]
impl Global for ShotsHome {}

#[cfg(test)]
#[path = "settings_file_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "settings_recorded_tests.rs"]
mod recorded;
