//! Read fuxx's settings file into a flat list of `key = value` entries. The format is
//! Ghostty-style `key = value`, but fuxx reads only its own file, never Ghostty's.
//!
//! Pure: no filesystem access here, `load` takes a `read` closure. The conventions come from
//! Ghostty 1.3.1: comments only on their own lines, values may be quoted, an empty value resets
//! the key, a repeated key accumulates, and `config-file` includes are relative to the including
//! file, `?`-prefixed when optional, and loaded after the including file's own lines.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

/// One `key = value` line. An empty `value` means "reset to the default".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub value: String,
}

/// Parse config text into entries, in order. Blank lines, `#` lines and lines without `=` are
/// skipped; there are no inline comments.
pub fn parse(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            Some(Entry {
                key: key.trim().to_string(),
                value: value.to_string(),
            })
        })
        .collect()
}

/// Replace every `key` line in `text` with one `key = value` line per value, leaving all other
/// lines (comments, other keys, blanks) exactly as written. The new lines go where the first old
/// one was, or at the end if the key was absent. No values just removes the key.
pub fn set_key(text: &str, key: &str, values: &[String]) -> String {
    let new_lines: String = values.iter().map(|v| format!("{key} = {v}\n")).collect();
    let mut out = String::new();
    let mut placed = false;
    for line in text.split_inclusive('\n') {
        // the same rules `parse` uses to find a line's key
        let trimmed = line.trim();
        let is_key = !trimmed.is_empty()
            && !trimmed.starts_with('#')
            && trimmed
                .split_once('=')
                .is_some_and(|(k, _)| k.trim() == key);
        if !is_key {
            out.push_str(line);
            if !line.ends_with('\n') {
                out.push('\n'); // an unterminated last line gets its newline
            }
        } else if !placed {
            out.push_str(&new_lines);
            placed = true;
        }
    }
    if !placed {
        out.push_str(&new_lines);
    }
    out
}

/// Write `text` to `path` through a temp file in the same directory and a rename, so a crash
/// never leaves a half-written settings file. The temp file is removed if anything fails.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    // Write through a symlink (dotfile managers link the config) rather than replacing it.
    let path = resolve_link(path);
    let path = path.as_path();
    let dir = path.parent().unwrap_or(Path::new(""));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = dir.join(format!("{name}.{}.tmp", std::process::id()));
    let written = std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(&tmp, text))
        .and_then(|_| std::fs::rename(&tmp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// Where a write to `path` should really land: the canonical path if it exists, the link's
/// target if it is a dangling symlink, else `path` itself.
fn resolve_link(path: &Path) -> PathBuf {
    if let Ok(real) = std::fs::canonicalize(path) {
        return real;
    }
    match std::fs::read_link(path) {
        Ok(target) => path.parent().unwrap_or(Path::new("")).join(target),
        Err(_) => path.to_path_buf(),
    }
}

/// fuxx's own settings file: `{XDG_CONFIG_HOME or ~/.config}/fuxx/config`.
pub fn settings_path(home: &Path, xdg_config_home: Option<&Path>) -> PathBuf {
    xdg_config_home
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join(".config"))
        .join("fuxx/config")
}

/// Entries of every existing file in `paths`, in order. Each file's `config-file` includes are
/// expanded after its own entries; the `config-file` entries themselves are dropped.
pub fn load(paths: &[PathBuf], read: &dyn Fn(&Path) -> Option<String>) -> Vec<Entry> {
    let mut seen: HashSet<PathBuf> = paths.iter().map(|p| normalize(p)).collect();
    let mut out = Vec::new();
    for path in paths {
        if let Some(text) = read(path) {
            load_file(path, &text, read, &mut seen, &mut out);
        }
    }
    out
}

/// Lexically drop `.` components and resolve `..` against the previous one (no filesystem access).
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn load_file(
    path: &Path,
    text: &str,
    read: &dyn Fn(&Path) -> Option<String>,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<Entry>,
) {
    let mut includes = Vec::new();
    for entry in parse(text) {
        if entry.key == "config-file" {
            includes.push(entry.value);
        } else {
            out.push(entry);
        }
    }
    let dir = path.parent().unwrap_or(Path::new(""));
    for include in includes {
        let (optional, name) = match include.strip_prefix('?') {
            Some(rest) => (true, rest),
            None => (false, include.as_str()),
        };
        if name.is_empty() {
            continue;
        }
        let target = normalize(&dir.join(name));
        if !seen.insert(target.clone()) {
            continue;
        }
        match read(&target) {
            Some(text) => load_file(&target, &text, read, seen, out),
            None if !optional => {
                eprintln!(
                    "[fuxx] config: included file not found: {}",
                    target.display()
                );
            }
            None => {}
        }
    }
}

/// First list entry: leave the setting out of the file and use the built-in default.
pub const DEFAULT_CHOICE: &str = "Default";

/// The last valid `key` entry wins: one of `choices`, named by `value` (any case); an empty value
/// resets to `default`. Returns the setting and a warning per invalid value (the previous value
/// stays), naming the choices.
pub fn choice_from_entries<T: Copy>(
    entries: &[Entry],
    key: &str,
    default: T,
    choices: &[T],
    value: fn(T) -> &'static str,
) -> (T, Vec<String>) {
    let mut chosen = default;
    let mut warnings = Vec::new();
    for entry in entries.iter().filter(|e| e.key == key) {
        let given = entry.value.trim().to_lowercase();
        if given.is_empty() {
            chosen = default;
        } else if let Some(&c) = choices.iter().find(|&&c| value(c) == given) {
            chosen = c;
        } else {
            let names: Vec<&str> = choices.iter().map(|&c| value(c)).collect();
            let (last, rest) = names.split_last().expect("at least one choice");
            warnings.push(format!(
                "{key} \"{}\": expected {} or {last}",
                entry.value,
                rest.join(", ")
            ));
        }
    }
    (chosen, warnings)
}

/// The last valid `key` entry wins (`on` / `off`, any case); an empty value resets to `default`.
/// Returns the setting and a warning per invalid value (the previous value stays).
pub fn switch_from_entries(entries: &[Entry], key: &str, default: bool) -> (bool, Vec<String>) {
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

/// What to write for a switch turned `on`: nothing for its `default`, so the line goes.
pub fn switch_values(on: bool, default: bool) -> Vec<String> {
    choice_values(on, default, |on| if on { "on" } else { "off" })
}

/// What to write for `choice`: nothing for the `default`, so the line goes, else its `value`.
pub fn choice_values<T: PartialEq>(
    choice: T,
    default: T,
    value: fn(T) -> &'static str,
) -> Vec<String> {
    if choice == default {
        vec![]
    } else {
        vec![value(choice).to_string()]
    }
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
