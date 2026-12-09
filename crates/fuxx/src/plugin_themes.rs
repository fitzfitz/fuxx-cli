//! Themes that installed plugins bring: which names the theme list gets, and the one config
//! line uninstalling a theme plugin must take out.
//!
//! Pure functions. `appearance` feeds in the plugin records and the names already taken.

use std::path::PathBuf;

use crate::plugin_store::{Folders, Record};
use fuxx_base::config as settings;

/// One theme from an installed plugin, as the theme list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginTheme {
    /// What the list shows and the `theme =` line names. Carries the plugin's name in brackets
    /// when the plain name was already taken.
    pub name: String,
    /// The plugin's display name.
    pub plugin: String,
    pub plugin_id: String,
    /// The theme file.
    pub path: PathBuf,
}

/// The plugin themes, in record order then each record's own order. A name equal (ignoring
/// case) to one in `taken` (the user's themes and the built-ins), to "Default" or to an earlier plugin
/// theme's becomes `<name> (<plugin name>)`, so a plugin can't hide a theme you already have.
pub fn list(f: &Folders, records: &[Record], taken: &[String]) -> Vec<PluginTheme> {
    let mut out: Vec<PluginTheme> = Vec::new();
    for record in records {
        for theme_path in &record.themes {
            let plain = std::path::Path::new(theme_path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| theme_path.clone());
            let clash = taken
                .iter()
                .map(String::as_str)
                .chain(std::iter::once(crate::prefs::DEFAULT_CHOICE))
                .chain(out.iter().map(|t| t.name.as_str()))
                .any(|n| n.eq_ignore_ascii_case(&plain));
            let name = if clash {
                format!("{plain} ({})", record.name)
            } else {
                plain
            };
            out.push(PluginTheme {
                name,
                plugin: record.name.clone(),
                plugin_id: record.id.clone(),
                path: f.plugin(&record.id).join(theme_path),
            });
        }
    }
    out
}

/// `config` without its `theme` line, when the last `theme` entry names one of `removed`
/// (plain, or either half of `light:A,dark:B`, ignoring case). `None` when nothing needs to
/// change. It reads only this file, never a `config-file` include.
pub fn config_without_theme(config: &str, removed: &[String]) -> Option<String> {
    let entries = settings::parse(config);
    let value = &entries.iter().rev().find(|e| e.key == "theme")?.value;
    let names_removed = |n: &str| removed.iter().any(|r| r.eq_ignore_ascii_case(n.trim()));
    let hit = names_removed(value)
        || value.split(',').any(|half| {
            half.trim()
                .strip_prefix("light:")
                .or_else(|| half.trim().strip_prefix("dark:"))
                .is_some_and(names_removed)
        });
    hit.then(|| settings::set_key(config, "theme", &[]))
}

#[cfg(test)]
#[path = "plugin_themes_tests.rs"]
mod tests;
