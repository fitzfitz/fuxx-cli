//! M11ai (the Markdown reader): the pure half of the Preview's new looks. Front matter is split
//! off before the parse; a `ReaderPlan` is worked out beside the parse, once per version: which
//! top-level quotes are callouts, which paragraphs are badge rows, each heading's slug, and the
//! "On this page" outline. Nothing here draws or touches GPUI, so all of it is tested.

use crate::agent_markdown::{self, Md, Span};
use crate::ui_tokens::reader::{FRONT_ROWS, JUMP_ROOM};
use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;

use alacritty_terminal::vte::ansi::Rgb;

use crate::file_tab::{TAB_WIDTH, expand_tabs};
use crate::highlight::Span as HlSpan;

#[derive(Clone, Debug, PartialEq)]
pub struct FrontTable {
    pub rows: Vec<(String, String)>,
    pub more: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Front {
    Table(FrontTable),
    Raw(String),
}

/// The front matter and the text after its closing line (`None`: the whole text).
pub fn front_matter(text: &str) -> (Option<Front>, &str) {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = body.split_inclusive('\n');
    match lines.next() {
        Some(first) if first.trim_end() == "---" => {}
        _ => return (None, text),
    }
    let start = body.len() - lines.clone().map(str::len).sum::<usize>();
    let mut at = start;
    for line in lines {
        let t = line.trim_end();
        if t == "---" || t == "..." {
            let block = &body[start..at];
            return (Some(parse_front(block)), &body[at + line.len()..]);
        }
        at += line.len();
    }
    (None, text)
}

/// Drop one matching pair of quotes round a value.
fn unquote(v: &str) -> &str {
    let v = v.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return v[1..v.len() - 1].trim();
        }
    }
    v
}

/// A line's key, if it is a top-level `key: value` (colon then space or end): (key, value). A
/// list item (`- name: x`, a list of maps under a key) is not one.
fn key_line(line: &str) -> Option<(&str, &str)> {
    if line.starts_with(char::is_whitespace) || line.starts_with("- ") || line == "-" {
        return None;
    }
    let mut from = 0;
    while let Some(i) = line[from..].find(':') {
        let at = from + i;
        let after = &line[at + 1..];
        if after.is_empty() || after.starts_with(' ') {
            let key = line[..at].trim_end();
            return (!key.is_empty()).then_some((key, after.trim()));
        }
        from = at + 1;
    }
    None
}

fn parse_front(block: &str) -> Front {
    let mut pairs: Vec<(String, Vec<String>, bool)> = Vec::new(); // key, parts, text block
    for line in block.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = key_line(line) {
            let text_block = value.starts_with('|') || value.starts_with('>');
            let mut parts = Vec::new();
            if !value.is_empty() && !text_block {
                let v = value
                    .strip_prefix('[')
                    .and_then(|v| v.strip_suffix(']'))
                    .unwrap_or(value);
                parts.push(unquote(v).to_string());
            }
            pairs.push((key.to_string(), parts, text_block));
        } else if line.starts_with(char::is_whitespace) || line.starts_with("- ") || t == "-" {
            match pairs.last_mut() {
                Some((_, parts, _)) => {
                    let item = t.strip_prefix("- ").unwrap_or(t.trim_start_matches('-'));
                    parts.push(unquote(item).to_string());
                }
                None => return Front::Raw(block.trim().to_string()),
            }
        } else {
            return Front::Raw(block.trim().to_string());
        }
    }
    let mut rows: Vec<(String, String)> = pairs
        .into_iter()
        .map(|(k, parts, text_block)| {
            let sep = if text_block { " " } else { ", " };
            (k, parts.join(sep))
        })
        .collect();
    let more = rows.len().saturating_sub(FRONT_ROWS);
    rows.truncate(FRONT_ROWS);
    Front::Table(FrontTable { rows, more })
}

/// A heading's plain text: text, code, bold, italic and link text; no image alt.
pub fn heading_text(spans: &[Span]) -> String {
    let mut out = String::new();
    for s in spans {
        match s {
            Span::Text(t) | Span::Code(t) | Span::Bold(t) | Span::Italic(t) => out.push_str(t),
            Span::Link { text, .. } => out.push_str(text),
            Span::Image { .. } | Span::LinkedImage { .. } => {}
        }
    }
    out
}

/// GitHub's heading slug.
pub fn slug(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// Slugs for headings in order; a repeat gets `-1`, `-2`, counted per base slug.
pub fn slugs(texts: &[String]) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    texts
        .iter()
        .map(|t| {
            let base = slug(t);
            let n = seen.entry(base.clone()).or_insert(0);
            let out = if *n == 0 { base } else { format!("{base}-{n}") };
            *n += 1;
            out
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callout {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl Callout {
    pub const ALL: [Callout; 5] = [
        Callout::Note,
        Callout::Tip,
        Callout::Important,
        Callout::Warning,
        Callout::Caution,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Callout::Note => "Note",
            Callout::Tip => "Tip",
            Callout::Important => "Important",
            Callout::Warning => "Warning",
            Callout::Caution => "Caution",
        }
    }

    fn marker(line: &str) -> Option<Callout> {
        let inner = line.trim().strip_prefix("[!")?.strip_suffix(']')?;
        Callout::ALL
            .into_iter()
            .find(|c| c.title().eq_ignore_ascii_case(inner))
    }
}

/// A top-level quote's blocks as a callout: its kind and its body (the marker line taken out).
pub fn callout(inner: &[Md]) -> Option<(Callout, Vec<Md>)> {
    let Some(Md::Para(spans)) = inner.first() else {
        return None;
    };
    let Some(Span::Text(first)) = spans.first() else {
        return None;
    };
    let (line, rest) = match first.split_once('\n') {
        Some((line, rest)) => (line, Some(rest)),
        None => (first.as_str(), None),
    };
    let kind = Callout::marker(line)?;
    if rest.is_none() && spans.len() > 1 {
        return None; // the marker is not alone on its line
    }
    let mut para: Vec<Span> = Vec::new();
    if let Some(r) = rest.filter(|r| !r.is_empty()) {
        para.push(Span::Text(r.to_string()));
    }
    para.extend(spans[1..].iter().cloned());
    let blank = para
        .iter()
        .all(|s| matches!(s, Span::Text(t) if t.trim().is_empty()));
    let mut body = Vec::new();
    if !blank {
        body.push(Md::Para(para));
    }
    body.extend(inner[1..].iter().cloned());
    Some((kind, body))
}

/// Whether an image source looks like a badge's.
pub fn is_badge_src(src: &str) -> bool {
    let (host, path) = match src.split_once("://") {
        Some((_, rest)) => match rest.find('/') {
            Some(i) => (rest[..i].to_ascii_lowercase(), &rest[i..]),
            None => (rest.to_ascii_lowercase(), ""),
        },
        None => (String::new(), src),
    };
    let host = host.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    const HOSTS: [&str; 4] = [
        "img.shields.io",
        "badgen.net",
        "badge.fury.io",
        "codecov.io",
    ];
    if HOSTS
        .iter()
        .any(|h| host == *h || host.ends_with(&format!(".{h}")))
    {
        return true;
    }
    let path = path.split(['?', '#']).next().unwrap_or("");
    path.to_ascii_lowercase().ends_with("badge.svg")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Badge {
    pub label: String,
    pub value: Option<String>,
    pub url: Option<String>,
    /// Its alt text was empty: the label is the word `badge`, drawn dim.
    pub empty: bool,
}

/// `"license: MIT"` becomes ("license", Some("MIT")); `""` becomes ("badge", None) (drawn dim).
pub fn pill(alt: &str) -> (String, Option<String>) {
    let alt = alt.trim();
    if alt.is_empty() {
        return ("badge".to_string(), None);
    }
    match alt.split_once(": ") {
        Some((label, value)) if !label.trim().is_empty() && !value.trim().is_empty() => {
            (label.trim().to_string(), Some(value.trim().to_string()))
        }
        _ => (alt.to_string(), None),
    }
}

/// A paragraph made only of badges and spaces: its badges.
pub fn badge_row(spans: &[Span]) -> Option<Vec<Badge>> {
    let mut badges = Vec::new();
    let mut all_badge_src = true;
    for s in spans {
        let (alt, src, url) = match s {
            Span::Text(t) if t.trim().is_empty() => continue,
            Span::Image { alt, url } => (alt, url, None),
            Span::LinkedImage { alt, src, url } => (alt, src, Some(url.clone())),
            _ => return None,
        };
        all_badge_src &= is_badge_src(src);
        let (label, value) = pill(alt);
        let empty = alt.trim().is_empty();
        badges.push(Badge {
            label,
            value,
            url,
            empty,
        });
    }
    (badges.len() >= 2 || (badges.len() == 1 && all_badge_src)).then_some(badges)
}

#[derive(Clone, Debug, PartialEq)]
pub enum BlockLook {
    Plain,
    Callout(Callout, Vec<Md>),
    Badges(Vec<Badge>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub block: usize,
    pub level: u8,
    pub text: String,
    pub slug: String,
}

/// An "On this page" entry: an index into `headings`.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub heading: usize,
    pub indent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Front,
    Block(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReaderPlan {
    pub front: Option<Front>,
    pub looks: Vec<BlockLook>,
    pub headings: Vec<Heading>,
    pub outline: Vec<Entry>,
    /// Each outline entry's list row, in order (worked out once, with the plan: the current
    /// entry is checked against them on scroll frames).
    pub outline_rows: Vec<usize>,
}

impl ReaderPlan {
    pub fn of(front: Option<Front>, blocks: &[Md]) -> ReaderPlan {
        let looks = blocks
            .iter()
            .map(|b| match b {
                Md::Quote(inner) => match callout(inner) {
                    Some((kind, body)) => BlockLook::Callout(kind, body),
                    None => BlockLook::Plain,
                },
                Md::Para(spans) => match badge_row(spans) {
                    Some(badges) => BlockLook::Badges(badges),
                    None => BlockLook::Plain,
                },
                _ => BlockLook::Plain,
            })
            .collect();
        let found: Vec<(usize, u8, String)> = blocks
            .iter()
            .enumerate()
            .filter_map(|(i, b)| match b {
                Md::Heading(level, spans) => Some((i, *level, heading_text(spans))),
                _ => None,
            })
            .collect();
        let texts: Vec<String> = found.iter().map(|(_, _, t)| t.clone()).collect();
        let headings: Vec<Heading> = found
            .into_iter()
            .zip(slugs(&texts))
            .map(|((block, level, text), slug)| Heading {
                block,
                level,
                text,
                slug,
            })
            .collect();
        let h1s = headings.iter().filter(|h| h.level == 1).count();
        let title_first = h1s == 1 && headings.first().is_some_and(|h| h.level == 1);
        let mut outline: Vec<Entry> = headings
            .iter()
            .enumerate()
            .filter(|(i, h)| h.level <= 3 && !(title_first && *i == 0))
            .map(|(i, h)| Entry {
                heading: i,
                indent: h.level == 3,
            })
            .collect();
        if outline.len() < 2 {
            outline.clear();
        }
        let mut plan = ReaderPlan {
            front,
            looks,
            headings,
            outline,
            outline_rows: Vec::new(),
        };
        plan.outline_rows = plan
            .outline
            .iter()
            .map(|e| plan.row_of_block(plan.headings[e.heading].block))
            .collect();
        plan
    }

    /// List rows: the blocks, plus one for the front matter when there is some to draw.
    pub fn rows(&self) -> usize {
        self.looks.len() + self.front_rows()
    }

    pub fn row_kind(&self, row: usize) -> RowKind {
        if self.front_rows() == 1 && row == 0 {
            RowKind::Front
        } else {
            RowKind::Block(row - self.front_rows())
        }
    }

    pub fn row_of_block(&self, block: usize) -> usize {
        block + self.front_rows()
    }

    /// 1 when a front matter table (or raw block) is drawn, else 0. An empty block draws nothing.
    pub fn front_rows(&self) -> usize {
        match &self.front {
            None => 0,
            Some(Front::Table(t)) if t.rows.is_empty() && t.more == 0 => 0,
            Some(_) => 1,
        }
    }

    /// The row of the heading a `#part` names: the slug exactly, else its lower case; the part
    /// is percent-decoded (plan-time call 11).
    pub fn anchor_row(&self, anchor: &str) -> Option<usize> {
        let part = percent_decode(anchor);
        let lower = part.to_lowercase();
        let at = self
            .headings
            .iter()
            .find(|h| h.slug == part)
            .or_else(|| self.headings.iter().find(|h| h.slug == lower))?;
        Some(self.row_of_block(at.block))
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(v) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Split, parse and plan a file's text (once per version).
pub fn read(text: &str) -> (Vec<Md>, ReaderPlan) {
    let (front, body) = front_matter(text);
    let blocks = agent_markdown::parse(body);
    let plan = ReaderPlan::of(front, &blocks);
    (blocks, plan)
}

/// Which outline entry is current (plan-time call 12): `rows[i]` is entry i's list row, in
/// order. The last entry reached (None until the first is); scrolled to the very end
/// (`at_end`), the last in view, if any is.
///
/// Binary searches (spec approach 2A), so a scroll frame asks about log2 of the entries. They
/// give what a scan from the end would, for predicates shaped as the Preview's are
/// (`FileTab::track_heading`, from GPUI's `ListState::bounds_for_item`):
/// - `reached` is true on a prefix of `rows`: every row above the list's top row, then rows
///   whose top is at or over the reach line. A row's top there is the list's top plus the
///   heights of the rows before it, never negative, so tops only grow down the list; a row
///   not measured has no bounds (false), and the last layout measured every row from the top
///   row to past the view's bottom, so any row it left unmeasured comes after all the true
///   ones (a remeasure unmeasures every row: then only the rows above the top are true).
/// - `in_view` (a measured row's top over the view's bottom; a row above the top row has no
///   bounds) is true on one run: over the rows not reached (all at or below the top row) on a
///   prefix, by the same growing tops; over the reached rows on a suffix (those above the top
///   row are not in view, those at or below it are: their tops are over the reach line, which
///   is over the bottom).
pub fn current_entry(
    rows: &[usize],
    at_end: bool,
    reached: impl Fn(usize) -> bool,
    in_view: impl Fn(usize) -> bool,
) -> Option<usize> {
    let reached_n = rows.partition_point(|r| reached(*r));
    if at_end {
        let below = rows[reached_n..].partition_point(|r| in_view(*r));
        if below > 0 {
            return Some(reached_n + below - 1);
        }
        // None below the reached rows in view: the last reached one, if it is.
        if reached_n > 0 && in_view(rows[reached_n - 1]) {
            return Some(reached_n - 1);
        }
    }
    reached_n.checked_sub(1)
}

/// How far into a heading's row a jump scrolls, so its text is `JUMP_ROOM` under the top.
pub fn jump_offset(gap_above: f32) -> f32 {
    (gap_above - JUMP_ROOM).max(0.0)
}

/// A file's path as shown in text for an agent or the clipboard: repo-relative when `rel` is
/// known, else `~/` under home, else the full path.
pub fn shown_path(rel: Option<&Path>, path: &Path, home: Option<&Path>) -> String {
    match (rel, home.and_then(|h| path.strip_prefix(h).ok())) {
        (Some(rel), _) => rel.display().to_string(),
        (None, Some(under)) => format!("~/{}", under.display()),
        (None, None) => path.display().to_string(),
    }
}

/// The copied heading link (plan-time call 10). Outside a repo and outside home: the full path.
pub fn heading_link(rel: Option<&Path>, path: &Path, home: Option<&Path>, slug: &str) -> String {
    format!("{}#{slug}", shown_path(rel, path, home))
}

/// The fence's language (plan-time call 8): its first word.
pub fn fence_lang(lang: Option<&str>) -> Option<&str> {
    let l = lang?.trim().trim_start_matches('{').trim_start_matches('.');
    let end = l
        .find(|c: char| c.is_whitespace() || matches!(c, ',' | '{' | '}'))
        .unwrap_or(l.len());
    let word = &l[..end];
    (!word.is_empty()).then_some(word)
}

/// A code block as drawn (M11ai): its text with tabs widened (`file_tab::expand_tabs`, lines
/// joined with `\n` as `str::lines` splits them), and its colour runs (`lines`: the
/// highlighter's spans, one `Vec` per line of `text`) moved onto that text, each colour passed
/// through `fit`.
pub fn code_runs(
    text: &str,
    lines: &[Vec<HlSpan>],
    fit: impl Fn(Rgb) -> Rgb,
) -> (String, Vec<(Range<usize>, Rgb)>) {
    let (mut shown, mut runs) = (String::new(), Vec::new());
    for (i, line) in text.split_inclusive('\n').enumerate() {
        if i > 0 {
            shown.push('\n');
        }
        let body = line.strip_suffix('\n').unwrap_or(line);
        let body = body.strip_suffix('\r').unwrap_or(body);
        let tabs: Vec<usize> = body.match_indices('\t').map(|(at, _)| at).collect();
        // Byte `b` of the line, in `shown`: each tab before it is `TAB_WIDTH` bytes there.
        let base = shown.len();
        let at = |b: usize| {
            let b = b.min(body.len());
            base + b + tabs.partition_point(|&t| t < b) * (TAB_WIDTH - 1)
        };
        for (r, c) in lines.get(i).into_iter().flatten() {
            let (from, to) = (at(r.start), at(r.end));
            if from < to {
                runs.push((from..to, fit(*c)));
            }
        }
        shown.push_str(&expand_tabs(body));
    }
    (shown, runs)
}

#[cfg(test)]
#[path = "md_reader_tests.rs"]
mod tests;
