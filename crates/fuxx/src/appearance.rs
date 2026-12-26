//! The look fuxx draws with: its font and size, and where its themes come from. The theme itself is the kit's
//! (`cx.theme()`). Every other setting is its feature's own (`settings_file::app_settings`). Must not: read the
//! settings file, or hold a feature's setting.

use std::path::{Path, PathBuf};

use fuxx_base::config::Entry;
use fuxx_plugins::store::{self as plugin_store, Folders};
use fuxx_plugins::themes::{self as plugin_themes, PluginTheme};
use fuxx_ui::theme::{self, Theme};
use gpui::{App, Font, Global, WindowAppearance};

use crate::fonts;

/// The font, and the themes there are to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub font: Font,
    /// In points, used as pixels as-is (as Ghostty does).
    pub font_size: f32,
    /// The last `theme` entry's value, if any.
    pub theme_name: Option<String>,
    pub font_settings: fonts::FontSettings,
    pub user_theme_dir: Option<PathBuf>,
    /// Where plugins live (none without `$HOME`).
    pub plugin_folders: Option<Folders>,
    /// The themes installed plugins bring, for the theme list and `read_theme_text`.
    pub plugin_themes: Vec<PluginTheme>,
}

impl Global for Appearance {}

impl Appearance {
    /// What sizes text: the rest (the themes there are, the one in use) changes no line's height.
    pub fn typeface(&self) -> (Font, fonts::FontSettings) {
        (self.font.clone(), self.font_settings.clone())
    }
}

/// The look the settings file's `entries` ask for, and the theme in use. `home` and `xdg` stand for `$HOME` and
/// `$XDG_CONFIG_HOME`: without a home there is no theme folder of yours and no plugins.
pub fn read(
    cx: &App,
    entries: &[Entry],
    home: Option<&Path>,
    xdg: Option<&Path>,
) -> (Appearance, Theme) {
    // A theme name is an absolute file, then a file in the user's theme folder, then a plugin's
    // theme, then a built-in.
    let user_dir = home.map(|h| theme::user_theme_dir(h, xdg));
    let plugin_folders = home.map(Folders::under);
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
    let theme = theme::resolve(entries, dark, &read_theme);

    // Register first, so the bundled fonts are known to CoreText before any text is shaped. The
    // list from before registering lets it skip JetBrains Mono when the user has their own. It
    // logs its own failure; the font still names the symbols font as last fallback either way.
    fonts::register_bundled_fonts(&cx.text_system().all_font_names());
    let font_settings = fonts::from_entries(entries);
    // Listed again: the bundled JetBrains Mono only shows up after registering.
    let font = fonts::gpui_font(&font_settings, &cx.text_system().all_font_names());
    let theme_name = entries
        .iter()
        .rev()
        .find(|e| e.key == "theme")
        .map(|e| e.value.clone())
        .filter(|v| !v.is_empty());
    let appearance = Appearance {
        font,
        font_size: font_settings.size,
        theme_name,
        font_settings,
        user_theme_dir: user_dir,
        plugin_folders,
        plugin_themes,
    };
    (appearance, theme)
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

#[cfg(test)]
#[path = "appearance_tests.rs"]
mod tests;
