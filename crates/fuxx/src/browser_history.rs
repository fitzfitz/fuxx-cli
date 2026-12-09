//! The browser tabs' visited pages (M11b), for the address field's suggestions, and what Enter in
//! that field opens.
//!
//! The list (`browser-history.json`, next to the sessions file) exists only while "Keep history
//! and data" (`browser-keep-data`) is on: visits are recorded only then, and the same wipe that
//! deletes the saved browser data deletes the file. Pure but for `BrowserHistory`, the run's copy
//! of the list (a GPUI global), and its file.

use std::path::{Path, PathBuf};

use gpui::{App, Global};
use serde::{Deserialize, Serialize};

use crate::browser_url::normalize_url;
use fuxx_base::config as settings;

/// At most this many history rows under the field (the search row comes after them).
pub const SUGGESTIONS: usize = 8;
/// The list keeps this many pages, the most recently visited.
pub const HISTORY_MAX: usize = 1000;
/// Where a search goes.
pub const SEARCH_URL: &str = "https://www.google.com/search?q=";

/// One page in the list: its address, its title when last seen, when it was last visited (Unix
/// seconds) and how many times.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Visit {
    pub url: String,
    #[serde(default)]
    pub title: String,
    pub last_visit: u64,
    pub visits: u32,
}

/// The file, under `$HOME`.
pub fn history_path(home: &Path) -> PathBuf {
    home.join("Library/Application Support/fuxx/browser-history.json")
}

/// A visit to `url` (titled `title`) at `now`: a known page is bumped and retitled, a new one
/// added; past `HISTORY_MAX`, the least recently visited go. Blank and `about:` pages aren't
/// kept.
pub fn record(list: &mut Vec<Visit>, url: &str, title: &str, now: u64) {
    if url.is_empty() || url.starts_with("about:") {
        return;
    }
    match list.iter_mut().find(|v| v.url == url) {
        Some(v) => {
            v.visits = v.visits.saturating_add(1);
            v.last_visit = now;
            if !title.trim().is_empty() {
                v.title = title.to_string();
            }
        }
        None => list.push(Visit {
            url: url.to_string(),
            title: title.to_string(),
            last_visit: now,
            visits: 1,
        }),
    }
    if list.len() > HISTORY_MAX {
        list.sort_by_key(|v| std::cmp::Reverse(v.last_visit));
        list.truncate(HISTORY_MAX);
    }
}

/// A page's title came (after its visit was recorded): the list says it too.
pub fn retitle(list: &mut [Visit], url: &str, title: &str) -> bool {
    match list.iter_mut().find(|v| v.url == url) {
        Some(v) if !title.trim().is_empty() && v.title != title => {
            v.title = title.to_string();
            true
        }
        _ => false,
    }
}

/// How much a page's visits count `age` seconds after its last one: fully for four days, then
/// less and less (as browsers rank "frecency").
fn frecency(v: &Visit, now: u64) -> u64 {
    const DAY: u64 = 24 * 60 * 60;
    let weight = match now.saturating_sub(v.last_visit) / DAY {
        0..=3 => 100,
        4..=13 => 70,
        14..=30 => 50,
        31..=89 => 30,
        _ => 10,
    };
    u64::from(v.visits) * weight
}

/// A URL without its scheme, and its host without a leading `www.`.
fn url_parts(url: &str) -> (&str, &str) {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    (rest, host.strip_prefix("www.").unwrap_or(host))
}

/// How well `v` matches what was typed (`typed`, lowercased): 0 when its host or address starts
/// with it, 1 when its title holds it; none otherwise.
fn tier(v: &Visit, typed: &str) -> Option<u8> {
    let url = v.url.to_lowercase();
    let (rest, host) = url_parts(&url);
    if host.starts_with(typed) || rest.starts_with(typed) || url.starts_with(typed) {
        return Some(0);
    }
    v.title.to_lowercase().contains(typed).then_some(1)
}

/// The history rows under the field for `typed`: pages whose host or address starts with it,
/// then those whose title holds it, each by frecency (the more recent first on a tie); at most
/// `SUGGESTIONS`. None for blank text.
pub fn suggest<'a>(list: &'a [Visit], typed: &str, now: u64) -> Vec<&'a Visit> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, &Visit)> = list
        .iter()
        .filter_map(|v| Some((tier(v, &typed)?, v)))
        .collect();
    found.sort_by(|(ta, a), (tb, b)| {
        ta.cmp(tb)
            .then(frecency(b, now).cmp(&frecency(a, now)))
            .then(b.last_visit.cmp(&a.last_visit))
    });
    found
        .into_iter()
        .take(SUGGESTIONS)
        .map(|(_, v)| v)
        .collect()
}

/// The Google search for `text`: every byte but the unreserved ones percent-encoded.
pub fn search_url(text: &str) -> String {
    format!(
        "{SEARCH_URL}{}",
        crate::browser_url::percent_encode(text.trim(), b"")
    )
}

/// The last row under the field: `Search Google for “text”`.
pub fn search_label(text: &str) -> String {
    format!("Search Google for \u{201c}{}\u{201d}", text.trim())
}

/// Whether typed text is an address rather than words to search for: one word with a dot, a
/// colon or a slash in it, or `localhost`.
pub(crate) fn looks_like_address(text: &str) -> bool {
    !text.contains(char::is_whitespace)
        && (text.contains(['.', ':', '/']) || text.eq_ignore_ascii_case("localhost"))
}

/// What Enter in the address field opens for `text`: an address, by the http/https rule
/// (`normalize_url`, which may refuse it: the error), else a Google search for the words.
pub fn enter_target(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("empty address".to_string());
    }
    if looks_like_address(text) {
        normalize_url(text)
    } else {
        Ok(search_url(text))
    }
}

/// The run's copy of the list, read from its file the first time it's wanted.
#[derive(Default)]
pub struct BrowserHistory {
    list: Option<Vec<Visit>>,
}

impl Global for BrowserHistory {}

impl BrowserHistory {
    /// Whether the list has been read (`list` would read its file on the UI thread otherwise).
    pub fn is_loaded(cx: &App) -> bool {
        cx.try_global::<BrowserHistory>()
            .is_some_and(|h| h.list.is_some())
    }

    /// The list read off the UI thread (`read_file`): kept unless it was read (or recorded to)
    /// meanwhile.
    pub fn set_loaded(list: Vec<Visit>, cx: &mut App) {
        let history = cx.default_global::<BrowserHistory>();
        if history.list.is_none() {
            history.list = Some(list);
        }
    }

    /// The list (read now if it hasn't been).
    pub fn list(cx: &mut App) -> &[Visit] {
        Self::loaded(cx)
    }

    /// A visit, written to the file off the UI thread. `keep`: "Keep history and data" is on;
    /// off, nothing is recorded.
    pub fn record(url: &str, title: &str, keep: bool, cx: &mut App) {
        if !keep {
            return;
        }
        let now = now_secs();
        record(Self::loaded(cx), url, title, now);
        Self::write(cx);
    }

    /// A visited page's title came: the list says it too (only while keeping history).
    pub fn retitle(url: &str, title: &str, keep: bool, cx: &mut App) {
        if keep && retitle(Self::loaded(cx), url, title) {
            Self::write(cx);
        }
    }

    /// The list the UI screenshots suggest from (never read from or written to a file).
    #[cfg(feature = "ui-shots")]
    pub fn set_for_shots(list: Vec<Visit>, cx: &mut App) {
        cx.default_global::<BrowserHistory>().list = Some(list);
    }

    /// The wipe: the list goes, and its file.
    pub fn forget(cx: &mut App) {
        cx.default_global::<BrowserHistory>().list = Some(Vec::new());
        let Some(path) = crate::workspace::home_dir().map(|h| history_path(&h)) else {
            return;
        };
        match std::fs::remove_file(&path) {
            Ok(()) => eprintln!("[fuxx] browser: history deleted"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => eprintln!("[fuxx] browser: couldn't delete {}: {e}", path.display()),
        }
    }

    fn loaded(cx: &mut App) -> &mut Vec<Visit> {
        let history = cx.default_global::<BrowserHistory>();
        history.list.get_or_insert_with(read_file)
    }

    fn write(cx: &mut App) {
        let Some(path) = crate::workspace::home_dir().map(|h| history_path(&h)) else {
            return;
        };
        let text = match serde_json::to_string(Self::loaded(cx)) {
            Ok(text) => text,
            Err(e) => return eprintln!("[fuxx] browser: history not saved: {e}"),
        };
        cx.background_executor()
            .spawn(async move {
                if let Err(e) = settings::write_atomic(&path, &text) {
                    eprintln!("[fuxx] browser: couldn't save {}: {e}", path.display());
                }
            })
            .detach();
    }
}

/// The file's list; empty when there is none or it can't be read. Blocking: the + menu reads it
/// on the background executor.
pub(crate) fn read_file() -> Vec<Visit> {
    let Some(path) = crate::workspace::home_dir().map(|h| history_path(&h)) else {
        return Vec::new();
    };
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
#[path = "browser_history_tests.rs"]
mod tests;
