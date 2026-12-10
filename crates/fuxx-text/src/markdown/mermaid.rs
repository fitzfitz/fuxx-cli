//! Mermaid diagrams in the Markdown Preview (M11ac Part 2): the pure parts.
//!
//! A fenced code block whose info string's first word is `mermaid` (any case) is drawn as a
//! diagram: rendered offline by the bundled mermaid.js in one hidden WebKit view
//! (`mermaid_render`), snapshotted to a PNG and shown as an image. Until it is ready (or if
//! it fails, or the file has too many diagrams, or this one is too large) the block stays
//! code, with one dim line under it saying why.
//!
//! Here: which blocks are diagrams and which may render (`plan`), the cache key (SHA-256 of
//! the source, light or dark) and the cache (`Lru`), the page the web view loads
//! (`page_html`) and the script each diagram runs (`render_script`), reading its answer
//! (`read_answer`), the snapshot's density (`density`), and the error line (`note`).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::markdown::Md;

/// The bundled mermaid.js (`assets/vendor/mermaid/`, see its README for the version).
pub const MERMAID_JS: &str = include_str!("../../../../assets/vendor/mermaid/mermaid.min.js");

/// At most this many diagrams are rendered per file; the rest stay code.
pub const MAX_DIAGRAMS: usize = 20;
/// A diagram's source over this many bytes stays code.
pub const MAX_SOURCE: usize = 50 * 1024;
/// The cache holds this many rendered diagrams (or errors), least recently used out first.
pub const CACHE_SIZE: usize = 64;
/// The densest snapshot (2 pixels per point, Retina's), and the most pixels a side or a whole
/// snapshot may have (a huge diagram is snapshotted less densely instead).
pub const MAX_DENSITY: f64 = 2.0;
pub const MAX_SIDE_PX: f64 = 8192.0;
pub const MAX_AREA_PX: f64 = 4096.0 * 4096.0;

/// What the line under a code block says when it isn't drawn as a diagram.
pub const TOO_MANY: &str = "more than 20 diagrams \u{2014} showing code";
pub const TOO_LARGE: &str = "too large";
/// The longest error kept for the line under the code (characters).
const ERROR_MAX: usize = 100;

/// Whether a code block's info string (`lang`, as the parser keeps it, trimmed) makes it a
/// Mermaid diagram: its first word is `mermaid`, in any case (`mermaid {init: …}` too).
pub fn is_mermaid(lang: Option<&str>) -> bool {
    lang.and_then(|l| l.split(|c: char| c.is_whitespace() || c == '{').next())
        .is_some_and(|word| word.eq_ignore_ascii_case("mermaid"))
}

/// A rendered diagram's cache key: the SHA-256 of its source, and whether it was drawn for a
/// dark theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub sha: [u8; 32],
    pub dark: bool,
}

/// The key for `source` drawn light or dark.
pub fn key(source: &str, dark: bool) -> Key {
    Key {
        sha: sha256(source.as_bytes()),
        dark,
    }
}

/// SHA-256, from macOS's CommonCrypto (in libSystem: no crate).
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    // CommonCrypto's `CC_SHA256_CTX`: 26 32-bit words.
    #[repr(C)]
    struct Ctx([u32; 26]);
    unsafe extern "C" {
        fn CC_SHA256_Init(c: *mut Ctx) -> i32;
        fn CC_SHA256_Update(c: *mut Ctx, data: *const std::ffi::c_void, len: u32) -> i32;
        fn CC_SHA256_Final(md: *mut u8, c: *mut Ctx) -> i32;
    }
    let mut ctx = Ctx([0; 26]);
    let mut out = [0u8; 32];
    // SAFETY: CommonCrypto's documented calls on a context of its size; each chunk is in
    // bounds, and `out` holds the 32 bytes `Final` writes.
    unsafe {
        CC_SHA256_Init(&mut ctx);
        for chunk in bytes.chunks(1 << 30) {
            CC_SHA256_Update(&mut ctx, chunk.as_ptr().cast(), chunk.len() as u32);
        }
        CC_SHA256_Final(out.as_mut_ptr(), &mut ctx);
    }
    out
}

/// What the Preview does with a Mermaid block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Render it (or show it from the cache).
    Diagram(Key),
    /// Past the first `MAX_DIAGRAMS` in the file: code, with `TOO_MANY`.
    TooMany,
    /// Over `MAX_SOURCE`: code, with `TOO_LARGE`.
    TooLarge,
}

/// For each of `blocks` (the file's top-level blocks), what the Preview does with it: `None`
/// for anything but a Mermaid block. The first `MAX_DIAGRAMS` Mermaid blocks (in order, a too
/// large one counted too) may render.
pub fn plan(blocks: &[Md], dark: bool) -> Vec<Option<Plan>> {
    let mut seen = 0;
    blocks
        .iter()
        .map(|md| {
            let Md::Code { lang, text } = md else {
                return None;
            };
            if !is_mermaid(lang.as_deref()) {
                return None;
            }
            seen += 1;
            Some(if seen > MAX_DIAGRAMS {
                Plan::TooMany
            } else if text.len() > MAX_SOURCE {
                Plan::TooLarge
            } else {
                Plan::Diagram(key(text, dark))
            })
        })
        .collect()
}

/// The line under a code block that isn't a diagram: `Mermaid: <why>`.
pub fn note(why: &str) -> String {
    format!("Mermaid: {why}")
}

/// An error from mermaid (or the renderer) made short for `note`: its first non-empty line,
/// trimmed (a parse error's with what it found instead: `Parse error on line 3: got 'EOF'`),
/// at most `ERROR_MAX` characters (with `…`).
pub fn short_error(raw: &str) -> String {
    let Some(first) = raw.lines().map(str::trim).find(|l| !l.is_empty()) else {
        return "unknown error".to_string();
    };
    // A parse error: what was found instead, from its "Expecting …, got 'X'" line.
    let found = raw
        .lines()
        .filter_map(|l| l.rsplit_once(", got "))
        .map(|(_, got)| got.trim())
        .next_back()
        .filter(|_| first.ends_with(':'));
    let line = match found {
        Some(got) => format!("{first} got {got}"),
        None => first.to_string(),
    };
    let line = line.as_str();
    if line.chars().count() <= ERROR_MAX {
        return line.to_string();
    }
    let mut short: String = line.chars().take(ERROR_MAX - 1).collect();
    short.push('…');
    short
}

/// A small least-recently-used map: `get` and `put` make an entry the newest; `put` past
/// `cap` entries, or past `budget` in all (each entry has a weight: a decoded image's bytes),
/// drops (and returns) the oldest. The newest entry always stays, however heavy.
pub struct Lru<K, V> {
    cap: usize,
    budget: usize,
    /// The weights' sum.
    weight: usize,
    /// Oldest first, with their weights.
    entries: VecDeque<(K, V, usize)>,
}

impl<K: PartialEq, V> Lru<K, V> {
    #[cfg(test)]
    pub fn new(cap: usize) -> Self {
        Self::with_budget(cap, usize::MAX)
    }

    pub fn with_budget(cap: usize, budget: usize) -> Self {
        Lru {
            cap,
            budget,
            weight: 0,
            entries: VecDeque::new(),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The weights' sum.
    #[cfg(any(test, feature = "test-support"))]
    pub fn weight(&self) -> usize {
        self.weight
    }

    /// The value for `key`, now the newest.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        let at = self.entries.iter().position(|(k, ..)| k == key)?;
        let entry = self.entries.remove(at)?;
        self.entries.push_back(entry);
        self.entries.back().map(|(_, v, _)| v)
    }

    /// `put_weighted` with no weight.
    #[cfg(test)]
    pub fn put(&mut self, key: K, value: V) -> Vec<(K, V)> {
        self.put_weighted(key, value, 0)
    }

    /// Keep `value` (weighing `weight`) for `key`, replacing any, as the newest; the entries
    /// dropped to stay within `cap` and `budget`, oldest first.
    #[cfg(test)]
    pub fn put_weighted(&mut self, key: K, value: V, weight: usize) -> Vec<(K, V)> {
        self.put_saying_why(key, value, weight)
            .into_iter()
            .map(|(k, v, _)| (k, v))
            .collect()
    }

    /// `put_weighted`, each dropped entry with whether it went for the count (`cap`) rather
    /// than the bytes (`budget`).
    pub fn put_saying_why(&mut self, key: K, value: V, weight: usize) -> Vec<(K, V, bool)> {
        if let Some(at) = self.entries.iter().position(|(k, ..)| *k == key)
            && let Some((_, _, old)) = self.entries.remove(at)
        {
            self.weight -= old;
        }
        self.entries.push_back((key, value, weight));
        self.weight += weight;
        let mut dropped = Vec::new();
        while self.entries.len() > 1 && (self.entries.len() > self.cap || self.weight > self.budget)
        {
            let for_count = self.entries.len() > self.cap;
            if let Some((k, v, w)) = self.entries.pop_front() {
                self.weight -= w;
                dropped.push((k, v, for_count));
            }
        }
        dropped
    }
}

/// A diagram's decoded image may use this many bytes of the cache's budget in all (256 MB):
/// past it the oldest go, as past `CACHE_SIZE`.
pub const CACHE_BYTES: usize = 256 * 1024 * 1024;
/// A diagram dropped from the cache isn't drawn again for this long if it's asked for at once
/// (more on screen than the cache holds): it shows as code with `TOO_MUCH` instead.
pub const REDRAW_PAUSE: Duration = Duration::from_secs(10);
pub const TOO_MUCH: &str = "too many large diagrams on screen \u{2014} showing code";
pub const CROWDED: &str = "more than 64 diagrams on screen \u{2014} showing code";

/// How a render ended.
pub enum Outcome<V> {
    /// Drawn: the image, and its decoded size in bytes.
    Drawn(V, usize),
    /// Mermaid couldn't draw it (kept: it won't draw next time either).
    Mermaid(String),
    /// WebKit failed (a timeout, the page's process gone, the page not loading): not kept as
    /// a diagram's answer; the next time it's asked for it renders once more.
    WebKit(String),
}

/// What the cache answers when a Preview asks for a diagram.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked<V> {
    Ready(V),
    Failed(String),
    /// Queued (or already): the code shows meanwhile.
    Waiting,
    /// Dropped from the cache just now for its bytes: code, with `TOO_MUCH`.
    TooMuch,
    /// Dropped from the cache just now for its count (`CACHE_SIZE`): code, with `CROWDED`.
    Crowded,
}

/// The diagrams' bookkeeping, apart from WebKit and GPUI (`mermaid_render` holds one): the
/// cache (`CACHE_SIZE` entries, `CACHE_BYTES`), the queue (each key once), who waits for each
/// (once per asker, `who`; `W` is what to tell them), WebKit failures waiting for their one
/// retry, and when diagrams were dropped for room.
pub struct Store<V, W> {
    cache: Lru<Key, Result<V, String>>,
    waiting: Vec<(Key, Vec<(u64, W)>)>,
    queue: VecDeque<(Key, String)>,
    /// WebKit failed once: rendered again the next time it's asked for.
    soft: Vec<Key>,
    /// Being rendered again after a WebKit failure: a second one is kept.
    retrying: Vec<Key>,
    dropped: VecDeque<(Key, Instant, Dropped)>,
}

/// Why an entry left the cache (what it shows during its pause).
#[derive(Clone, Debug, PartialEq)]
enum Dropped {
    /// For the bytes (`CACHE_BYTES`): `TOO_MUCH`.
    Bytes,
    /// For the count (`CACHE_SIZE`): `CROWDED`.
    Count,
    /// It was Mermaid's error: still that error.
    Error(String),
}

impl<V: Clone, W> Store<V, W> {
    pub fn new(cap: usize, budget: usize) -> Self {
        Store {
            cache: Lru::with_budget(cap, budget),
            waiting: Vec::new(),
            queue: VecDeque::new(),
            soft: Vec::new(),
            retrying: Vec::new(),
            dropped: VecDeque::new(),
        }
    }

    /// `who` asks for `key` (drawn from `source`) at `now`; `tell` is how to tell them when
    /// it's ready (kept once per `who`).
    pub fn ask(&mut self, key: Key, source: &str, who: u64, tell: W, now: Instant) -> Asked<V> {
        if let Some(done) = self.cache.get(&key) {
            return match done {
                Ok(v) => Asked::Ready(v.clone()),
                Err(e) => Asked::Failed(e.clone()),
            };
        }
        while self
            .dropped
            .front()
            .is_some_and(|(_, at, _)| now.saturating_duration_since(*at) >= REDRAW_PAUSE)
        {
            self.dropped.pop_front();
        }
        if let Some((_, _, why)) = self.dropped.iter().rev().find(|(k, ..)| *k == key) {
            return match why {
                Dropped::Bytes => Asked::TooMuch,
                Dropped::Count => Asked::Crowded,
                Dropped::Error(e) => Asked::Failed(e.clone()),
            };
        }
        if let Some(at) = self.soft.iter().position(|k| *k == key) {
            self.soft.remove(at);
            self.retrying.push(key);
        }
        match self.waiting.iter_mut().find(|(k, _)| *k == key) {
            Some((_, waiters)) if waiters.iter().any(|(w, _)| *w == who) => {}
            Some((_, waiters)) => waiters.push((who, tell)),
            None => {
                self.waiting.push((key, vec![(who, tell)]));
                self.queue.push_back((key, source.to_string()));
            }
        }
        Asked::Waiting
    }

    /// The next job someone still wants: each waiter kept only if `wanted` says so; a job
    /// nobody wants any more is dropped with its waiters.
    pub fn next_job(&mut self, mut wanted: impl FnMut(&Key, &W) -> bool) -> Option<(Key, String)> {
        while let Some((key, source)) = self.queue.pop_front() {
            if let Some(at) = self.waiting.iter().position(|(k, _)| *k == key) {
                self.waiting[at].1.retain(|(_, tell)| wanted(&key, tell));
                if !self.waiting[at].1.is_empty() {
                    return Some((key, source));
                }
                self.waiting.remove(at);
            }
            self.retrying.retain(|k| *k != key);
        }
        None
    }

    /// `key`'s render ended at `now`: whom to tell, and the images dropped from the cache for
    /// room (to free).
    pub fn finish(&mut self, key: Key, outcome: Outcome<V>, now: Instant) -> (Vec<W>, Vec<V>) {
        let tell = match self.waiting.iter().position(|(k, _)| *k == key) {
            Some(at) => self
                .waiting
                .remove(at)
                .1
                .into_iter()
                .map(|(_, t)| t)
                .collect(),
            None => Vec::new(),
        };
        let retried = match self.retrying.iter().position(|k| *k == key) {
            Some(at) => {
                self.retrying.remove(at);
                true
            }
            None => false,
        };
        let dropped = match outcome {
            Outcome::Drawn(v, bytes) => self.cache.put_saying_why(key, Ok(v), bytes),
            Outcome::Mermaid(e) => self.cache.put_saying_why(key, Err(e), 0),
            Outcome::WebKit(e) if retried => self.cache.put_saying_why(key, Err(e), 0),
            Outcome::WebKit(_) => {
                // Bounded: a key nobody asks for again is forgotten after a while.
                if self.soft.len() >= CACHE_SIZE {
                    self.soft.remove(0);
                }
                self.soft.push(key);
                Vec::new()
            }
        };
        let mut freed = Vec::new();
        for (k, done, for_count) in dropped {
            if self.dropped.len() >= CACHE_SIZE {
                self.dropped.pop_front();
            }
            let why = match done {
                Ok(v) => {
                    freed.push(v);
                    if for_count {
                        Dropped::Count
                    } else {
                        Dropped::Bytes
                    }
                }
                Err(e) => Dropped::Error(e),
            };
            self.dropped.push_back((k, now, why));
        }
        (tell, freed)
    }

    /// When the latest pause for a diagram dropped from the cache ends (the Previews draw
    /// again then, so a diagram shown as code meanwhile is asked for again).
    pub fn pause_until(&self) -> Option<Instant> {
        self.dropped.back().map(|(_, at, _)| *at + REDRAW_PAUSE)
    }

    /// Diagrams (and errors) cached, their images' bytes, and jobs queued.
    #[cfg(any(test, feature = "test-support"))]
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.cache.len(), self.cache.weight(), self.queue.len())
    }
}

/// Mermaid's theme for fuxx's light or dark theme.
pub fn mermaid_theme(dark: bool) -> &'static str {
    if dark { "dark" } else { "default" }
}

/// The page behind a diagram's snapshot: its background (Mermaid's own for the theme).
pub fn page_background(dark: bool) -> &'static str {
    // Mermaid's `dark` theme is drawn for `#333` (its `background`); `default` for white.
    if dark { "#333333" } else { "#ffffff" }
}

/// The script WebKit injects into the page (a `WKUserScript`, which the page's policy doesn't
/// govern): the bundled mermaid.js, and Mermaid set up to draw only when asked
/// (`startOnLoad: false`), in `strict` security, in the theme for `dark`.
pub fn user_script(dark: bool) -> String {
    format!("{MERMAID_JS}\n;{}", init_js(dark))
}

/// Whether the web view may go where a navigation asks: only its own page, loaded from a
/// string (`about:blank`), in its main frame. Everything else (links, redirects, frames, a
/// script setting `location`) is cancelled.
pub fn navigation_allowed(main_frame: bool, url: &str) -> bool {
    main_frame && url == "about:blank"
}

/// The page the hidden web view loads (with no base URL): a Content-Security-Policy that
/// allows no request and no script of the page's own (only its inline styles, and `data:`
/// images and fonts), its colours, and the box diagrams are drawn in.
pub fn page_html(dark: bool) -> String {
    format!(
        r#"<!doctype html>
<html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="{CSP}">
<style>
html, body {{ margin: 0; padding: 0; background: {bg}; }}
#out {{ position: absolute; left: 0; top: 0; display: inline-block; padding: 16px; background: {bg}; }}
</style>
</head><body><div id="out"></div></body></html>"#,
        bg = page_background(dark),
    )
}

/// The page's policy: nothing may be fetched (no `connect-src`, no remote script, style,
/// image, font, frame or media), and no script of the page's own runs (not even an inline
/// event handler in a diagram's label); only inline styles, and `data:` images and fonts,
/// which Mermaid makes itself. mermaid.js comes in as a user script (`user_script`), and
/// each diagram through `callAsyncJavaScript`: the page's policy doesn't govern either.
const CSP: &str = "default-src 'none'; script-src 'none'; style-src 'unsafe-inline'; \
                   img-src data:; font-src data:";

/// Mermaid set up for the theme for `dark`: drawn only when asked, in strict security (HTML
/// tags in labels encoded, click handlers off; a `click … href` link survives, sanitised, and
/// is inert in a snapshot).
fn init_js(dark: bool) -> String {
    format!(
        "mermaid.initialize({{ startOnLoad: false, securityLevel: 'strict', theme: '{}' }});",
        mermaid_theme(dark)
    )
}

/// The body of the async function that draws `source` (`callAsyncJavaScript`): Mermaid set
/// to the theme for `dark`, the diagram rendered into `#out` at its natural size, and
/// `{"w", "h"}` (its size in CSS pixels, the padding round it included) answered as JSON;
/// or `{"error"}` with Mermaid's message.
pub fn render_script(source: &str, dark: bool) -> String {
    // serde_json escapes quotes, backslashes and control characters, and the source is a
    // string in the script, never code. (U+2028 and U+2029 are valid in a JS string.)
    let source = serde_json::to_string(source).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"const out = document.getElementById('out');
out.innerHTML = '';
document.body.style.background = '{bg}';
out.style.background = '{bg}';
try {{
  {init}
  window.__fuxxN = (window.__fuxxN || 0) + 1;
  const id = 'fuxx-mermaid-' + window.__fuxxN;
  const {{ svg }} = await mermaid.render(id, {source});
  out.innerHTML = svg;
  const el = out.querySelector('svg');
  if (!el) {{ return JSON.stringify({{ error: 'no diagram was drawn' }}); }}
  const vb = el.viewBox && el.viewBox.baseVal;
  const box = el.getBoundingClientRect();
  const w = vb && vb.width > 0 ? vb.width : box.width;
  const h = vb && vb.height > 0 ? vb.height : box.height;
  el.setAttribute('width', w);
  el.setAttribute('height', h);
  el.style.maxWidth = 'none';
  const r = out.getBoundingClientRect();
  return JSON.stringify({{ w: Math.ceil(r.width), h: Math.ceil(r.height) }});
}} catch (e) {{
  out.innerHTML = '';
  document.querySelectorAll('[id^="dfuxx-mermaid-"], [id^="fuxx-mermaid-"]').forEach(n => n.remove());
  return JSON.stringify({{ error: String((e && e.message) || e) }});
}}"#,
        bg = page_background(dark),
        init = init_js(dark),
    )
}

/// A diagram's size in CSS pixels (points), from `render_script`'s answer; or its error.
pub fn read_answer(text: &str) -> Result<(f64, f64), String> {
    let answer: serde_json::Value =
        serde_json::from_str(text).map_err(|_| "the renderer's answer wasn't readable")?;
    if let Some(error) = answer.get("error") {
        return Err(error
            .as_str()
            .map_or_else(|| error.to_string(), str::to_string));
    }
    let side = |k: &str| answer.get(k).and_then(serde_json::Value::as_f64);
    match (side("w"), side("h")) {
        (Some(w), Some(h)) if w >= 1.0 && h >= 1.0 && w.is_finite() && h.is_finite() => Ok((w, h)),
        _ => Err("the diagram came out empty".to_string()),
    }
}

/// How many pixels per point a `w` × `h` diagram is snapshotted at: `MAX_DENSITY`, less for
/// a diagram so large a side would pass `MAX_SIDE_PX` or the whole `MAX_AREA_PX`.
pub fn density(w: f64, h: f64) -> f64 {
    let (w, h) = (w.max(1.0), h.max(1.0));
    MAX_DENSITY
        .min(MAX_SIDE_PX / w)
        .min(MAX_SIDE_PX / h)
        .min((MAX_AREA_PX / (w * h)).sqrt())
}

#[cfg(test)]
#[path = "mermaid_tests.rs"]
mod tests;
