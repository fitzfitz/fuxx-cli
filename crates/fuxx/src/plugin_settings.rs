//! Declared plugin settings (M11au, note 94): the `setting.<name> = <type> <default> <label>`
//! lines of a plugin's `fuxx-plugin.conf`, the values the user chose (kept in fuxx's own settings
//! file as `plugin.<id>.<name> = <value>`), and which of them `plugins.zsh` exports.
//!
//! Pure text: nothing here reads or writes a file.

use fuxx_base::config::{self as settings, Entry};

/// What kind of value a setting holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// `on` or `off`.
    Bool,
    /// A plain decimal: `3`, `0.5`, `-1`.
    Number,
    /// A kind this fuxx doesn't know, from a records file a newer fuxx wrote. Never shown or
    /// exported: `plugin_store` drops it when it reads the file, and no value fits it.
    #[serde(other)]
    Unknown,
}

/// One declared setting.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Setting {
    pub name: String,
    pub kind: Kind,
    pub default: String,
    /// What the page shows; the name when the line has none.
    pub label: String,
}

/// The manifest key prefix of a declared setting.
pub const KEY_PREFIX: &str = "setting.";
/// The settings-file key prefix of a stored value.
pub const CONFIG_PREFIX: &str = "plugin.";
/// The environment name prefix of an exported value.
pub const ENV_PREFIX: &str = "FUXX_PLUGIN_SETTING_";

/// A setting's name: `a-z`, `0-9` and `_`, starting with a letter, 1 to 40 characters, so the
/// exported name is always a valid shell name.
pub fn valid_name(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name.as_bytes()[0].is_ascii_lowercase()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// A plain decimal: an optional `-`, digits, and an optional `.` with digits.
pub fn is_number(text: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let t = text.strip_prefix('-').unwrap_or(text);
    match t.split_once('.') {
        Some((whole, frac)) => digits(whole) && digits(frac),
        None => digits(t),
    }
}

/// True when `value` is a value of `kind`.
pub fn fits(kind: Kind, value: &str) -> bool {
    match kind {
        Kind::Bool => value == "on" || value == "off",
        Kind::Number => is_number(value),
        Kind::Unknown => false,
    }
}

/// True when `a` and `b` are the same value of `kind` (numbers as numbers: `3.0` is `3`).
pub fn same(kind: Kind, a: &str, b: &str) -> bool {
    match kind {
        Kind::Bool => a == b,
        Kind::Number => match (a.parse::<f64>(), b.parse::<f64>()) {
            (Ok(x), Ok(y)) => x == y,
            _ => a == b,
        },
        Kind::Unknown => a == b,
    }
}

/// One `setting.<name>` line's value (`<type> <default> <label>`), or `None` when it's malformed.
pub fn parse_line(name: &str, value: &str) -> Option<Setting> {
    if !valid_name(name) {
        return None;
    }
    let value = value.trim_start();
    let (kind, rest) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
    let kind = match kind {
        "bool" => Kind::Bool,
        "number" => Kind::Number,
        _ => return None,
    };
    let rest = rest.trim_start();
    let (default, label) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    if !fits(kind, default) {
        return None;
    }
    let label = label.trim();
    Some(Setting {
        name: name.to_string(),
        kind,
        default: default.to_string(),
        label: if label.is_empty() { name } else { label }.to_string(),
    })
}

/// The declared settings in a manifest's entries, in file order. A malformed line is skipped; a
/// name declared twice keeps its first place and its last line.
pub fn parse(entries: &[Entry]) -> Vec<Setting> {
    let mut out: Vec<Setting> = Vec::new();
    for e in entries {
        let Some(name) = e.key.strip_prefix(KEY_PREFIX) else {
            continue;
        };
        let Some(s) = parse_line(name, &e.value) else {
            continue;
        };
        match out.iter_mut().find(|o| o.name == s.name) {
            Some(o) => *o = s,
            None => out.push(s),
        }
    }
    out
}

/// The settings-file key of plugin `id`'s setting `name`.
pub fn config_key(id: &str, name: &str) -> String {
    format!("{CONFIG_PREFIX}{id}.{name}")
}

/// The name a value is exported as: `FUXX_PLUGIN_SETTING_<NAME>`.
pub fn env_name(name: &str) -> String {
    format!("{ENV_PREFIX}{}", name.to_ascii_uppercase())
}

/// The value the user stored for `id`'s `s`, if it is one of its kind (the last line wins).
fn stored<'a>(values: &'a [Entry], id: &str, s: &Setting) -> Option<&'a str> {
    let key = config_key(id, &s.name);
    values
        .iter()
        .rev()
        .find(|e| e.key == key)
        .map(|e| e.value.as_str())
        .filter(|v| fits(s.kind, v))
}

/// What the page shows for `id`'s `s`: the stored value, else the default.
pub fn current(values: &[Entry], id: &str, s: &Setting) -> String {
    stored(values, id, s).unwrap_or(&s.default).to_string()
}

/// What `plugins.zsh` exports for plugin `id`: `(env name, value)` for each declared setting whose
/// stored value fits its kind and differs from the default, in declaration order. A name the
/// manifest reader would refuse is skipped: the records file can be edited by hand, and the
/// names go into the generated zsh bare.
pub fn changed(values: &[Entry], id: &str, declared: &[Setting]) -> Vec<(String, String)> {
    declared
        .iter()
        .filter(|s| valid_name(&s.name))
        .filter_map(|s| {
            let v = stored(values, id, s)?;
            (!same(s.kind, v, &s.default)).then(|| (env_name(&s.name), v.to_string()))
        })
        .collect()
}

/// The lines to write for `s` set to `value`: none (the line goes) for the default.
pub fn values_for(s: &Setting, value: &str) -> Vec<String> {
    if same(s.kind, value, &s.default) {
        Vec::new()
    } else {
        vec![value.to_string()]
    }
}

/// The `plugin.*` entries of a settings file's entries: the stored plugin values.
pub fn plugin_values(entries: &[Entry]) -> Vec<Entry> {
    entries
        .iter()
        .filter(|e| e.key.starts_with(CONFIG_PREFIX))
        .cloned()
        .collect()
}

/// `config` without plugin `id`'s `plugin.<id>.*` lines, or `None` when it has none.
pub fn config_without_plugin(config: &str, id: &str) -> Option<String> {
    let prefix = format!("{CONFIG_PREFIX}{id}.");
    let keys: Vec<String> = settings::parse(config)
        .into_iter()
        .map(|e| e.key)
        .filter(|k| k.starts_with(&prefix))
        .collect();
    if keys.is_empty() {
        return None;
    }
    Some(keys.iter().fold(config.to_string(), |text, k| {
        settings::set_key(&text, k, &[])
    }))
}

#[cfg(test)]
#[path = "plugin_settings_tests.rs"]
mod tests;
