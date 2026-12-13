//! The look fuxx starts with: theme, font and size from fuxx's own settings file.
//!
//! `load` is the only place that touches the real filesystem and environment for the config; all
//! the decisions live in the tested pure functions of `settings`, `theme` and `fonts`. It
//! runs once at startup (no live reload) and the result is an app global that views read.

use std::path::{Path, PathBuf};

use gpui::{App, Font, Global, WindowAppearance};

use crate::fonts;
use crate::restore::RestoreMode;
use crate::theme::{self, Theme};
use fuxx_agent::presets::{self, Preset};
use fuxx_base::config::{self as settings, Entry, choice_from_entries};
use fuxx_plugins::store::{self as plugin_store, Folders};
use fuxx_plugins::themes::{self as plugin_themes, PluginTheme};

pub struct Appearance {
    pub theme: Theme,
    pub font: Font,
    /// In points, used as pixels as-is (as Ghostty does).
    pub font_size: f32,
    /// The last `theme` entry's value, if any.
    pub theme_name: Option<String>,
    pub font_settings: fonts::FontSettings,
    pub settings_path: Option<PathBuf>,
    pub user_theme_dir: Option<PathBuf>,
    /// Where plugins live (none without `$HOME`).
    pub plugin_folders: Option<Folders>,
    /// The themes installed plugins bring, for the theme list and `read_theme_text`.
    pub plugin_themes: Vec<PluginTheme>,
    /// The values chosen for plugins' declared settings: the `plugin.<id>.<name>` lines (M11au).
    pub plugin_values: Vec<Entry>,
    /// The agent presets: built-ins plus `agent-preset` lines.
    pub presets: Vec<Preset>,
    pub restore: RestoreMode,
    /// `scripting = on|off`: whether the scripting socket starts (default on).
    pub scripting: bool,
    /// `persistent-sessions = on|off`: sessions run in the background service and survive
    /// quitting (default off). Read at startup; changing it takes effect the next launch.
    pub persistent: bool,
    /// `animations = on|off`: the status marks' motion (default on). macOS Reduce motion stops
    /// it too (see `reduce_motion`).
    pub animations: bool,
    /// `browser-address-bar = on|off`: the browser windows' address field (default on).
    pub browser_address_bar: bool,
    /// `status-bar = on|off`: the bar at the window's bottom (M11v part 3; default on).
    pub status_bar: bool,
    /// `agent-sweep = on|off`: a light runs once round the agent box when its tab is shown
    /// (2026-11-22; default on).
    pub agent_sweep: bool,
    /// `festive = on|off`: snow behind agent chats from Dec 1 to Jan 6 (a chore after M11ba; default on).
    pub festive: bool,
    /// `agent-suggestions = on|off`: Claude guesses your next message after a turn, shown as
    /// faint text in the empty box (a chore after M11ar; default on). Read when an agent starts.
    pub agent_suggestions: bool,
    /// `agent-protocol = terminal | acp`: how new agent tabs talk to their agent (M11av); Terminal Agentic by default.
    pub agent_protocol: fuxx_agent::providers::Protocol,
    /// `browser-keep-data = on|off`: browser windows opened from now on keep cookies, logins and
    /// site data on disk between runs (default off: each run starts from nothing).
    pub browser_keep_data: bool,
    /// `check-updates = on|off`: whether a bundled fuxx asks GitHub for a newer release at launch
    /// and once a day (default on). Fuxx → Check for Updates… works either way.
    pub check_updates: bool,
    /// `usage-ping = on|off`: whether a bundled fuxx sends its anonymous daily usage ping (M11bg; default on;
    /// nothing goes before you have seen the notice).
    pub usage_ping: bool,
    /// `cursor-style = bar|underline|hollow|block`: the terminal cursor's shape when no program
    /// has chosen one (default bar).
    pub cursor_style: CursorShapeSetting,
    /// `cursor-glide = on|off`: the cursor slides to where it goes (default on).
    pub cursor_glide: bool,
    /// `cursor-glow = on|off`: the cursor breathes instead of blinking (default on).
    pub cursor_glow: bool,
    /// Closing an agent or terminal tab asks first (the 2026-11-24 chores).
    pub confirm_close: bool,
    /// `cursor-color = status|theme`: the cursor takes its terminal's status colour (`status`,
    /// the default, true) or always the theme's cursor colour (`theme`, false).
    pub cursor_follows_status: bool,
    /// `cursor-fun = off|trail|sparks`: an optional effect on the cursor (default off).
    pub cursor_fun: CursorFun,
    /// `open-links-in = split|tab|browser`: where a clicked link opens (batch 3, chore 6).
    pub open_links_in: OpenLinksIn,
    /// `temp-files-keep = off|1d|7d|30d`: how long closed tabs' temp folders stay (the
    /// temp-files chore; default 7d).
    pub temp_files_keep: crate::temp_files::Keep,
    /// `agent-sessions-keep = off|30d|90d`: how long fuxx's agent sessions stay unused (M11az; default off).
    pub agent_sessions_keep: crate::agent_sessions::Keep,
    /// `command-blocks = on|off`: new terminals' zsh gets fuxx's integration, and the window
    /// draws command blocks (default on, M11l).
    pub command_blocks: bool,
    /// `shell-cards = on|off`: a zsh tab with fuxx's marks shows each finished command as a card
    /// (default on, M11ab).
    pub shell_cards: bool,
    /// `file-wrap = on|off`: file tabs wrap long lines at their width (default off, M11x).
    pub file_wrap: bool,
    /// `sound-enter` / `sound-ctrl-c` (M11s): each key's sound link, as typed (`SoundKey::ALL`
    /// order); empty: none.
    pub sound_links: [String; SOUNDS],
    /// `sound-enter-on` / `sound-ctrl-c-on`: each key's sound switched on (the default) or off.
    pub sound_on: [bool; SOUNDS],
}

impl Global for Appearance {}

/// The `cursor-style` setting: the shape fuxx draws when no program has chosen one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CursorShapeSetting {
    #[default]
    Bar,
    Underline,
    Hollow,
    Block,
}

impl CursorShapeSetting {
    /// In Preferences' order.
    pub const ALL: [CursorShapeSetting; 4] = [
        CursorShapeSetting::Bar,
        CursorShapeSetting::Underline,
        CursorShapeSetting::Hollow,
        CursorShapeSetting::Block,
    ];

    /// As written in the settings file.
    pub fn value(self) -> &'static str {
        match self {
            CursorShapeSetting::Bar => "bar",
            CursorShapeSetting::Underline => "underline",
            CursorShapeSetting::Hollow => "hollow",
            CursorShapeSetting::Block => "block",
        }
    }

    /// As Preferences shows it.
    pub fn label(self) -> &'static str {
        match self {
            CursorShapeSetting::Bar => "Bar",
            CursorShapeSetting::Underline => "Underline",
            CursorShapeSetting::Hollow => "Hollow",
            CursorShapeSetting::Block => "Block",
        }
    }
}

/// The `cursor-fun` setting: an optional effect on the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CursorFun {
    #[default]
    Off,
    Trail,
    Sparks,
}

impl CursorFun {
    /// In Preferences' order.
    pub const ALL: [CursorFun; 3] = [CursorFun::Off, CursorFun::Trail, CursorFun::Sparks];

    /// As written in the settings file.
    pub fn value(self) -> &'static str {
        match self {
            CursorFun::Off => "off",
            CursorFun::Trail => "trail",
            CursorFun::Sparks => "sparks",
        }
    }

    /// As Preferences shows it.
    pub fn label(self) -> &'static str {
        match self {
            CursorFun::Off => "Off",
            CursorFun::Trail => "Trail",
            CursorFun::Sparks => "Sparks",
        }
    }
}

/// `open-links-in = split|tab|browser` (batch 3, chore 6): where a clicked link opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OpenLinksIn {
    /// A browser split on the right (reused once there).
    #[default]
    Split,
    /// A new tab in the pane you clicked in.
    ThisPane,
    /// Your default browser.
    Browser,
}

impl OpenLinksIn {
    /// In Preferences' order.
    pub const ALL: [OpenLinksIn; 3] = [
        OpenLinksIn::Split,
        OpenLinksIn::ThisPane,
        OpenLinksIn::Browser,
    ];

    /// As written in the settings file.
    pub fn value(self) -> &'static str {
        match self {
            OpenLinksIn::Split => "split",
            OpenLinksIn::ThisPane => "tab",
            OpenLinksIn::Browser => "browser",
        }
    }

    /// As Preferences shows it.
    pub fn label(self) -> &'static str {
        match self {
            OpenLinksIn::Split => "Split on the right",
            OpenLinksIn::ThisPane => "Tab in this pane",
            OpenLinksIn::Browser => "Default browser",
        }
    }
}

/// `open-links-in`, a browser split by default (see `choice_from_entries`).
fn open_links_from_entries(entries: &[Entry]) -> (OpenLinksIn, Vec<String>) {
    choice_from_entries(
        entries,
        "open-links-in",
        OpenLinksIn::default(),
        &OpenLinksIn::ALL,
        OpenLinksIn::value,
    )
}

/// `temp-files-keep`, 7 days by default (see `choice_from_entries`).
fn temp_keep_from_entries(entries: &[Entry]) -> (crate::temp_files::Keep, Vec<String>) {
    use crate::temp_files::Keep;
    choice_from_entries(
        entries,
        "temp-files-keep",
        Keep::default(),
        &Keep::ALL,
        Keep::value,
    )
}

/// `agent-sessions-keep`, off by default (see `choice_from_entries`).
fn sessions_keep_from_entries(entries: &[Entry]) -> (crate::agent_sessions::Keep, Vec<String>) {
    use crate::agent_sessions::Keep;
    choice_from_entries(
        entries,
        "agent-sessions-keep",
        Keep::default(),
        &Keep::ALL,
        Keep::value,
    )
}

/// An environment variable as a path; unset or empty counts as absent.
fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// The last valid `scripting` entry wins (`on` / `off`, any case); an empty value resets to on.
/// Returns the setting and a warning per invalid value (the previous value stays).
fn scripting_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    let mut on = true;
    let mut warnings = Vec::new();
    for entry in entries.iter().filter(|e| e.key == "scripting") {
        match entry.value.trim().to_lowercase().as_str() {
            "" | "on" => on = true,
            "off" => on = false,
            _ => warnings.push(format!("scripting \"{}\": expected on or off", entry.value)),
        }
    }
    (on, warnings)
}

/// The last valid `persistent-sessions` entry wins (`on` / `off`, any case); an empty value
/// resets to off. Returns the setting and a warning per invalid value (the previous value stays).
fn persistent_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    let mut on = false;
    let mut warnings = Vec::new();
    for entry in entries.iter().filter(|e| e.key == "persistent-sessions") {
        match entry.value.trim().to_lowercase().as_str() {
            "" | "off" => on = false,
            "on" => on = true,
            _ => warnings.push(format!(
                "persistent-sessions \"{}\": expected on or off",
                entry.value
            )),
        }
    }
    (on, warnings)
}

/// The last valid `animations` entry wins (`on` / `off`, any case); an empty value resets to on.
/// Returns the setting and a warning per invalid value (the previous value stays).
fn animations_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    let mut on = true;
    let mut warnings = Vec::new();
    for entry in entries.iter().filter(|e| e.key == "animations") {
        match entry.value.trim().to_lowercase().as_str() {
            "" | "on" => on = true,
            "off" => on = false,
            _ => warnings.push(format!(
                "animations \"{}\": expected on or off",
                entry.value
            )),
        }
    }
    (on, warnings)
}

/// The last valid `key` entry wins (`on` / `off`, any case); an empty value resets to `default`.
/// Returns the setting and a warning per invalid value (the previous value stays).
pub(crate) fn switch_from_entries(
    entries: &[Entry],
    key: &str,
    default: bool,
) -> (bool, Vec<String>) {
    let mut on = default;
    let mut warnings = Vec::new();
    for entry in entries.iter().filter(|e| e.key == key) {
        match entry.value.trim().to_lowercase().as_str() {
            "" => on = default,
            "on" => on = true,
            "off" => on = false,
            _ => warnings.push(format!("{key} \"{}\": expected on or off", entry.value)),
        }
    }
    (on, warnings)
}

/// `browser-address-bar`, on by default (see `switch_from_entries`).
fn browser_address_bar_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "browser-address-bar", true)
}

/// `status-bar`, on by default (see `switch_from_entries`).
fn status_bar_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "status-bar", true)
}

/// `agent-sweep`, on by default (see `switch_from_entries`).
fn agent_sweep_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "agent-sweep", true)
}

/// `festive`, on by default (see `switch_from_entries`).
fn festive_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "festive", true)
}

/// `agent-suggestions`, on by default (see `switch_from_entries`).
fn agent_suggestions_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "agent-suggestions", true)
}

/// `browser-keep-data`, off by default (see `switch_from_entries`).
fn browser_keep_data_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "browser-keep-data", false)
}

/// How many sounds there are (`SoundKey::ALL`): Enter, Ctrl + C and the banner's (M11x).
const SOUNDS: usize = crate::sounds::SoundKey::ALL.len();

/// `sound-enter`, `sound-ctrl-c` and `sound-banner` (M11s, M11x), in `SoundKey::ALL` order: each key's last line (a
/// blank one clears it); empty when it has none.
fn sound_links_from_entries(entries: &[Entry]) -> [String; SOUNDS] {
    crate::sounds::SoundKey::ALL.map(|key| {
        entries
            .iter()
            .rev()
            .find(|e| e.key == key.key())
            .map_or_else(String::new, |e| e.value.trim().to_string())
    })
}

/// `sound-enter-on` and `sound-ctrl-c-on` (M11s): each key's sound is on unless switched off
/// (see `switch_from_entries`), in `SoundKey::ALL` order.
fn sound_on_from_entries(entries: &[Entry]) -> ([bool; SOUNDS], Vec<String>) {
    let mut warnings = vec![];
    let on = crate::sounds::SoundKey::ALL.map(|key| {
        let (on, w) = switch_from_entries(entries, key.switch_key(), true);
        warnings.extend(w);
        on
    });
    (on, warnings)
}

/// `check-updates`, on by default (see `switch_from_entries`).
fn check_updates_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "check-updates", true)
}

/// `usage-ping`, on by default (see `switch_from_entries`).
fn usage_ping_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "usage-ping", true)
}

/// `cursor-style`, bar by default (see `choice_from_entries`).
fn cursor_style_from_entries(entries: &[Entry]) -> (CursorShapeSetting, Vec<String>) {
    choice_from_entries(
        entries,
        "cursor-style",
        CursorShapeSetting::default(),
        &CursorShapeSetting::ALL,
        CursorShapeSetting::value,
    )
}

/// `file-wrap`, off by default (see `switch_from_entries`).
fn file_wrap_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "file-wrap", false)
}

/// `shell-cards`, on by default (M11ab; see `switch_from_entries`).
fn shell_cards_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "shell-cards", true)
}

/// `command-blocks`, on by default (see `switch_from_entries`).
fn command_blocks_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "command-blocks", true)
}

/// `cursor-glide`, on by default (see `switch_from_entries`).
fn cursor_glide_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "cursor-glide", true)
}

/// `confirm-close`, on by default (see `switch_from_entries`).
fn confirm_close_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "confirm-close", true)
}

/// `cursor-glow`, on by default (see `switch_from_entries`).
fn cursor_glow_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    switch_from_entries(entries, "cursor-glow", true)
}

/// `cursor-color = status|theme` as "follows the status": `status` (the default) is true.
fn cursor_color_from_entries(entries: &[Entry]) -> (bool, Vec<String>) {
    choice_from_entries(entries, "cursor-color", true, &[true, false], |follows| {
        if follows { "status" } else { "theme" }
    })
}

/// `cursor-fun`, off by default (see `choice_from_entries`).
fn cursor_fun_from_entries(entries: &[Entry]) -> (CursorFun, Vec<String>) {
    choice_from_entries(
        entries,
        "cursor-fun",
        CursorFun::default(),
        &CursorFun::ALL,
        CursorFun::value,
    )
}

/// Read fuxx's settings file and build the appearance. Never fails: anything missing or
/// unreadable falls back to the defaults.
pub fn load(cx: &App) -> Appearance {
    load_from(cx, fuxx_base::paths::home(), env_path("XDG_CONFIG_HOME"))
}

/// `load`, with `home` and `xdg` for `$HOME` and `$XDG_CONFIG_HOME`.
fn load_from(cx: &App, home: Option<PathBuf>, xdg: Option<PathBuf>) -> Appearance {
    let read_file = |p: &Path| std::fs::read_to_string(p).ok();
    let settings_path = home
        .as_deref()
        .map(|h| settings::settings_path(h, xdg.as_deref()));
    let (entries, config_note): (Vec<Entry>, String) = match (&home, &settings_path) {
        (Some(_), Some(path)) => {
            let text = read_file(path);
            let note = format!(
                "{} ({})",
                path.display(),
                if text.is_some() { "found" } else { "not found" }
            );
            (settings::load(std::slice::from_ref(path), &read_file), note)
        }
        _ => {
            eprintln!("[fuxx] config: $HOME is unset; using the defaults");
            (vec![], "none ($HOME unset)".to_string())
        }
    };

    // A theme name is an absolute file, then a file in the user's theme folder, then a plugin's
    // theme, then a built-in. Without $HOME there is no user folder and no plugins.
    let user_dir = home
        .as_deref()
        .map(|h| theme::user_theme_dir(h, xdg.as_deref()));
    let plugin_folders = home.as_deref().map(Folders::under);
    let plugin_themes = match &plugin_folders {
        Some(f) => {
            let taken: Vec<String> = user_theme_names(user_dir.as_deref())
                .into_iter()
                .chain(theme::BUILTIN_THEMES.iter().map(|s| s.to_string()))
                .collect();
            plugin_themes::list(f, &plugin_store::load(f), &taken)
        }
        None => vec![],
    };
    let read_theme = |name: &str| read_theme_text(name, user_dir.as_deref(), &plugin_themes);
    let dark = !matches!(
        cx.window_appearance(),
        WindowAppearance::Light | WindowAppearance::VibrantLight
    );
    let theme = theme::resolve(&entries, dark, &read_theme);

    // Register first, so the bundled fonts are known to CoreText before any text is shaped. The
    // list from before registering lets it skip JetBrains Mono when the user has their own. It
    // logs its own failure; the font still names the symbols font as last fallback either way.
    fonts::register_bundled_fonts(&cx.text_system().all_font_names());
    let settings = fonts::from_entries(&entries);
    // Listed again: the bundled JetBrains Mono only shows up after registering.
    let font = fonts::gpui_font(&settings, &cx.text_system().all_font_names());

    let theme_name = entries
        .iter()
        .rev()
        .find(|e| e.key == "theme")
        .map(|e| e.value.as_str())
        .filter(|v| !v.is_empty());
    let theme_label = theme_name.unwrap_or("default");
    eprintln!(
        "[fuxx] config: {config_note}, font {} {}pt, theme {theme_label}",
        font.family, settings.size
    );

    let (presets, preset_warnings) = presets::from_entries(&entries);
    fuxx_agent::providers::acp::set_added(&presets::custom_agents(&entries).0);
    let (restore, restore_warnings) = RestoreMode::from_entries(&entries);
    let (scripting, scripting_warnings) = scripting_from_entries(&entries);
    let (persistent, persistent_warnings) = persistent_from_entries(&entries);
    let (animations, animations_warnings) = animations_from_entries(&entries);
    let (browser_address_bar, address_bar_warnings) = browser_address_bar_from_entries(&entries);
    let (status_bar, status_bar_warnings) = status_bar_from_entries(&entries);
    let (agent_sweep, agent_sweep_warnings) = agent_sweep_from_entries(&entries);
    let (festive, festive_warnings) = festive_from_entries(&entries);
    let (agent_suggestions, suggestions_warnings) = agent_suggestions_from_entries(&entries);
    let (agent_protocol, acp_warnings) = fuxx_agent::providers::protocol::from_entries(&entries);
    let (browser_keep_data, keep_data_warnings) = browser_keep_data_from_entries(&entries);
    let (check_updates, check_updates_warnings) = check_updates_from_entries(&entries);
    let (usage_ping, usage_ping_warnings) = usage_ping_from_entries(&entries);
    let (cursor_style, cursor_style_warnings) = cursor_style_from_entries(&entries);
    let (cursor_glide, cursor_glide_warnings) = cursor_glide_from_entries(&entries);
    let (cursor_glow, cursor_glow_warnings) = cursor_glow_from_entries(&entries);
    let (confirm_close, confirm_close_warnings) = confirm_close_from_entries(&entries);
    let (cursor_follows_status, cursor_color_warnings) = cursor_color_from_entries(&entries);
    let (cursor_fun, cursor_fun_warnings) = cursor_fun_from_entries(&entries);
    let (open_links_in, open_links_warnings) = open_links_from_entries(&entries);
    let (temp_files_keep, temp_keep_warnings) = temp_keep_from_entries(&entries);
    let (agent_sessions_keep, sessions_keep_warnings) = sessions_keep_from_entries(&entries);
    let (command_blocks, command_blocks_warnings) = command_blocks_from_entries(&entries);
    let (shell_cards, shell_cards_warnings) = shell_cards_from_entries(&entries);
    let (file_wrap, file_wrap_warnings) = file_wrap_from_entries(&entries);
    let (sound_on, sound_on_warnings) = sound_on_from_entries(&entries);
    for warning in preset_warnings
        .iter()
        .chain(&restore_warnings)
        .chain(&scripting_warnings)
        .chain(&persistent_warnings)
        .chain(&animations_warnings)
        .chain(&address_bar_warnings)
        .chain(&status_bar_warnings)
        .chain(&agent_sweep_warnings)
        .chain(&festive_warnings)
        .chain(&suggestions_warnings)
        .chain(&acp_warnings)
        .chain(&keep_data_warnings)
        .chain(&check_updates_warnings)
        .chain(&usage_ping_warnings)
        .chain(&cursor_style_warnings)
        .chain(&cursor_glide_warnings)
        .chain(&cursor_glow_warnings)
        .chain(&confirm_close_warnings)
        .chain(&cursor_color_warnings)
        .chain(&cursor_fun_warnings)
        .chain(&open_links_warnings)
        .chain(&temp_keep_warnings)
        .chain(&sessions_keep_warnings)
        .chain(&command_blocks_warnings)
        .chain(&shell_cards_warnings)
        .chain(&file_wrap_warnings)
        .chain(&sound_on_warnings)
    {
        eprintln!("[fuxx] config: {warning}");
    }

    Appearance {
        theme,
        font,
        font_size: settings.size,
        theme_name: theme_name.map(str::to_string),
        font_settings: settings,
        settings_path,
        user_theme_dir: user_dir,
        plugin_folders,
        plugin_themes,
        plugin_values: fuxx_plugins::settings::plugin_values(&entries),
        presets,
        restore,
        scripting,
        persistent,
        animations,
        browser_address_bar,
        status_bar,
        agent_sweep,
        festive,
        agent_suggestions,
        agent_protocol,
        browser_keep_data,
        check_updates,
        usage_ping,
        cursor_style,
        cursor_glide,
        cursor_glow,
        confirm_close,
        cursor_follows_status,
        cursor_fun,
        open_links_in,
        temp_files_keep,
        agent_sessions_keep,
        command_blocks,
        shell_cards,
        file_wrap,
        sound_links: sound_links_from_entries(&entries),
        sound_on,
    }
}

/// The names of the files in the user's theme folder (none if there is no folder). Hidden files
/// such as `.DS_Store` are not themes.
pub fn user_theme_names(dir: Option<&Path>) -> Vec<String> {
    let Some(entries) = dir.and_then(|d| std::fs::read_dir(d).ok()) else {
        return vec![];
    };
    entries
        .filter_map(Result::ok)
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.'))
        .collect()
}

/// A theme's text by name: an absolute file, then a file in the user's folder, then a plugin
/// theme with that exact listed name, then a built-in. The user's own file always wins.
pub fn read_theme_text(
    name: &str,
    user_dir: Option<&Path>,
    plugin_themes: &[PluginTheme],
) -> Option<String> {
    let read_file = |p: &Path| std::fs::read_to_string(p).ok();
    let path = Path::new(name);
    if path.is_absolute() {
        return read_file(path);
    }
    user_dir
        .and_then(|dir| read_file(&dir.join(name)))
        .or_else(|| {
            plugin_themes
                .iter()
                .find(|t| t.name == name)
                .and_then(|t| read_file(&t.path))
        })
        .or_else(|| theme::builtin_theme(name).map(str::to_string))
}

/// Re-read the settings and replace the global; observers (every view) then redraw.
pub fn reload(cx: &mut App) {
    #[cfg(feature = "ui-shots")]
    if let Some(dir) = cx.try_global::<ShotsHome>().map(|h| h.0.clone()) {
        let appearance = load_from(cx, Some(dir.clone()), Some(dir));
        cx.set_global(appearance);
        return;
    }
    let appearance = load(cx);
    cx.set_global(appearance);
}

/// The screenshots: while set, a reload reads the settings and themes from this folder (as
/// both `HOME` and `XDG_CONFIG_HOME`), never your own.
#[cfg(feature = "ui-shots")]
pub struct ShotsHome(pub PathBuf);

#[cfg(feature = "ui-shots")]
impl Global for ShotsHome {}

#[cfg(test)]
#[path = "appearance_tests.rs"]
mod tests;
