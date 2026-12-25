//! Theme files and settings into a `Theme` (Ghostty's rules), and the built-in themes. Pure:
//! `resolve` takes a `read_theme` closure. Must not: read files itself.

#[allow(unused_imports)]
use super::*;

/// A palette index: decimal, or with a `0x`/`0o`/`0b` prefix.
pub(super) fn parse_index(s: &str) -> Option<usize> {
    let s = s.trim();
    let (digits, radix) = if let Some(r) = s.strip_prefix("0x") {
        (r, 16)
    } else if let Some(r) = s.strip_prefix("0o") {
        (r, 8)
    } else if let Some(r) = s.strip_prefix("0b") {
        (r, 2)
    } else {
        (s, 10)
    };
    usize::from_str_radix(digits, radix).ok()
}

pub(super) fn skip(key: &str, value: &str) {
    eprintln!("[fuxx] config: ignoring bad value for `{key}`: {value:?}");
}

/// Set a required color: empty resets to `default`, a bad value is skipped.
pub(super) fn set_color(slot: &mut Rgb, e: &Entry, default: Rgb) {
    if e.value.is_empty() {
        *slot = default;
    } else if let Some(c) = parse_color(&e.value) {
        *slot = c;
    } else {
        skip(&e.key, &e.value);
    }
}

/// Set an optional color: empty or `cell-*` clears it, a bad value is skipped.
pub(super) fn set_optional(slot: &mut Option<Rgb>, e: &Entry) {
    if e.value.is_empty() || e.value == "cell-foreground" || e.value == "cell-background" {
        *slot = None;
    } else if let Some(c) = parse_color(&e.value) {
        *slot = Some(c);
    } else {
        skip(&e.key, &e.value);
    }
}

/// Apply the color keys of `entries` to `theme`, in order. Other keys are ignored.
pub fn apply(theme: &mut Theme, entries: &[Entry]) {
    for e in entries {
        match e.key.as_str() {
            "background" => set_color(&mut theme.background, e, DEFAULT_BACKGROUND),
            "foreground" => set_color(&mut theme.foreground, e, DEFAULT_FOREGROUND),
            "cursor-color" => set_optional(&mut theme.cursor, e),
            "cursor-text" => set_optional(&mut theme.cursor_text, e),
            "selection-background" => set_optional(&mut theme.selection_background, e),
            "selection-foreground" => set_optional(&mut theme.selection_foreground, e),
            "chrome-accent" => set_optional(&mut theme.chrome.accent, e),
            "chrome-canvas" => set_optional(&mut theme.chrome.canvas, e),
            "chrome-working" => set_optional(&mut theme.chrome.working, e),
            "chrome-waiting" => set_optional(&mut theme.chrome.waiting, e),
            "chrome-done" => set_optional(&mut theme.chrome.done, e),
            "palette" => {
                if e.value.is_empty() {
                    theme.palette = DEFAULT_PALETTE;
                    continue;
                }
                let parsed = e
                    .value
                    .split_once('=')
                    .and_then(|(n, c)| Some((parse_index(n)?, parse_color(c)?)));
                match parsed {
                    Some((n, c)) if n < 16 => theme.palette[n] = c,
                    Some(_) => {} // 16..=255 are not stored
                    None => skip(&e.key, &e.value),
                }
            }
            _ => {}
        }
    }
}

/// Pick the theme name from a `theme` value: plain, or `light:A,dark:B` in either order.
pub(super) fn pick_theme_name(value: &str, dark: bool) -> Option<String> {
    let want = if dark { "dark" } else { "light" };
    if value.contains("light:") || value.contains("dark:") {
        value.split(',').find_map(|part| {
            let (k, v) = part.split_once(':')?;
            (k.trim() == want).then(|| v.trim().to_string())
        })
    } else {
        Some(value.trim().to_string())
    }
}

/// Defaults, then the named theme (if any), then the user's own entries on top.
pub fn resolve(
    entries: &[Entry],
    dark: bool,
    read_theme: &dyn Fn(&str) -> Option<String>,
) -> Theme {
    let mut theme = Theme::default();
    let name = entries
        .iter()
        .rev()
        .find(|e| e.key == "theme")
        .and_then(|e| pick_theme_name(&e.value, dark))
        .filter(|n| !n.is_empty());
    if let Some(name) = name {
        let path_like = name.contains('/') && !Path::new(&name).is_absolute();
        let text = if path_like || name == "." || name == ".." {
            None
        } else {
            read_theme(&name)
        };
        match text {
            Some(text) => {
                let inner: Vec<Entry> = parse(&text)
                    .into_iter()
                    .filter(|e| e.key != "theme" && e.key != "config-file")
                    .collect();
                apply(&mut theme, &inner);
            }
            None => eprintln!(
                "[fuxx] config: theme {name:?} not found, using defaults (built in: {})",
                BUILTIN_THEMES.join(", ")
            ),
        }
    }
    // Your own `background` without your own `chrome-canvas`: the theme's canvas was picked for
    // its background, not yours, so the panel is derived from yours (dark-panel chore).
    let own = |key: &str| {
        entries
            .iter()
            .any(|e| e.key == key && !e.value.trim().is_empty())
    };
    if own("background") && !own("chrome-canvas") {
        theme.chrome.canvas = None;
    }
    apply(&mut theme, entries);
    let mut theme = theme.with_dark_panel();
    // One selection everywhere (batch 3, chore 3): the terminal's is the chrome's wash, its
    // glyphs kept where they read (`selected_ink`), over whatever a theme file set; only your
    // own `selection-background` wins (with whatever foreground goes with it).
    if !own("selection-background") {
        theme.selection_background = Some(theme.ui().selection);
        if !own("selection-foreground") {
            theme.selection_foreground = None;
        }
    }
    theme
}

/// The folder for the user's own theme files: `{XDG_CONFIG_HOME or ~/.config}/fuxx/themes`.
pub fn user_theme_dir(home: &Path, xdg_config_home: Option<&Path>) -> PathBuf {
    xdg_config_home
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join(".config"))
        .join("fuxx/themes")
}

/// The themes built into fuxx (from iTerm2-Color-Schemes, MIT; see `assets/themes/`).
pub const BUILTIN_THEMES: [&str; 6] = [
    "Catppuccin Mocha",
    "Catppuccin Latte",
    "Dracula",
    "Nord",
    "Gruvbox Dark",
    "TokyoNight",
];

/// The text of a built-in theme: the upstream file, then fuxx's own chrome colours for it
/// (`assets/themes/chrome/`, from the theme's official palette; 2026-11-20). The name match is
/// exact and case-sensitive.
pub fn builtin_theme(name: &str) -> Option<&'static str> {
    macro_rules! with_chrome {
        ($file:literal) => {
            concat!(
                include_str!(concat!("../../../../assets/themes/", $file)),
                "\n",
                include_str!(concat!("../../../../assets/themes/chrome/", $file)),
            )
        };
    }
    Some(match name {
        "Catppuccin Mocha" => with_chrome!("Catppuccin Mocha"),
        "Catppuccin Latte" => with_chrome!("Catppuccin Latte"),
        "Dracula" => with_chrome!("Dracula"),
        "Nord" => with_chrome!("Nord"),
        "Gruvbox Dark" => with_chrome!("Gruvbox Dark"),
        "TokyoNight" => with_chrome!("TokyoNight"),
        _ => return None,
    })
}

/// Every built-in theme, resolved as `theme = <name>` does, and the default theme (for the
/// contrast tests here and in the UI pieces that push colours on their own surfaces).
#[cfg(any(test, feature = "test-support"))]
pub fn every_theme() -> Vec<(&'static str, Theme)> {
    let entries = |text: &str| fuxx_base::config::parse(text);
    let mut all: Vec<_> = BUILTIN_THEMES
        .iter()
        .map(|&name| {
            let t = resolve(&entries(&format!("theme = {name}")), true, &|n| {
                builtin_theme(n).map(str::to_string)
            });
            (name, t)
        })
        .collect();
    all.push(("default", resolve(&[], true, &|_| None)));
    all
}
