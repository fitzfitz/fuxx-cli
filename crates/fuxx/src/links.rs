//! Link detection under a grid point: OSC 8 hyperlinks first, then plain-text URLs. Command
//! block tags (`fuxx-block:` hyperlinks, M11l) are never links: they are not shown, hovered
//! or opened, and the plain-text search still runs on their cell.
//!
//! Security boundary: only `http://`, `https://` and `mailto:` are ever returned (`allowed`),
//! so program output can never make fuxx open `file://` or other schemes. Plain-text matching
//! and punctuation trimming mirror Zed's `crates/terminal/src/alacritty/hyperlinks.rs`.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Boundary, Direction, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::search::{RegexIter, RegexSearch};

use std::path::{Path, PathBuf};

use crate::blocks::URI_PREFIX;

/// Zed's `URL_REGEX`, narrowed to the allowed schemes.
const URL_REGEX: &str =
    "(https://|http://|mailto:)[^\u{0000}-\u{001F}\u{007F}-\u{009F}<>\"\\s{-}\\^⟨⟩`']+";

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub url: String,
    pub start: Point,
    pub end: Point,
}

/// Only these schemes may ever be opened (case-insensitive).
pub fn allowed(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

pub struct LinkFinder {
    regex: RegexSearch,
}

impl LinkFinder {
    pub fn new() -> Self {
        Self {
            regex: RegexSearch::new(URL_REGEX).expect("URL regex is valid"),
        }
    }

    /// The link under `point`: an OSC 8 hyperlink if the cell has one, else a plain-text URL.
    /// Returns `None` unless the URL's scheme is `allowed`.
    pub fn find<L: EventListener>(&mut self, term: &Term<L>, point: Point) -> Option<Link> {
        let link = Self::osc8(term, point).or_else(|| self.plain(term, point))?;
        allowed(&link.url).then_some(link)
    }

    /// The cell's OSC 8 link. A command block's tag (M11l) is not one: the cell is read as
    /// plain text.
    fn osc8<L: EventListener>(term: &Term<L>, point: Point) -> Option<Link> {
        let uri = term.grid()[point].hyperlink()?.uri().to_string();
        if uri.starts_with(URI_PREFIX) {
            return None;
        }
        let same = |col: usize| {
            term.grid()[Point::new(point.line, alacritty_terminal::index::Column(col))]
                .hyperlink()
                .is_some_and(|h| h.uri() == uri)
        };
        let mut start = point.column.0;
        while start > 0 && same(start - 1) {
            start -= 1;
        }
        let mut end = point.column.0;
        while end + 1 < term.columns() && same(end + 1) {
            end += 1;
        }
        Some(Link {
            url: uri,
            start: Point::new(point.line, alacritty_terminal::index::Column(start)),
            end: Point::new(point.line, alacritty_terminal::index::Column(end)),
        })
    }

    fn plain<L: EventListener>(&mut self, term: &Term<L>, point: Point) -> Option<Link> {
        let found = RegexIter::new(
            term.line_search_left(point),
            term.line_search_right(point),
            Direction::Right,
            term,
            &mut self.regex,
        )
        .find(|m| m.contains(&point))?;
        let (start, mut end) = (*found.start(), *found.end());
        let text = term.bounds_to_string(start, end);
        let url = trim_url(&text);
        if url.is_empty() {
            return None;
        }
        let trimmed = text.chars().count() - url.chars().count();
        if trimmed > 0 {
            end = end.sub(term, Boundary::Grid, trimmed);
        }
        // The point may sit on trimmed punctuation, which is not part of the link.
        if point > end {
            return None;
        }
        Some(Link {
            url: url.to_string(),
            start,
            end,
        })
    }
}

/// A file path in a terminal's output (batch 3, chore 6), maybe with a line and a column
/// (`src/main.rs:42:7`): a path with a `/` or a name with an extension.
const PATH_REGEX: &str = "[~.A-Za-z0-9_+@-]*(/[A-Za-z0-9_.+@-]+)+(:[0-9]+){0,2}|[A-Za-z0-9_+@-][A-Za-z0-9_.+@-]*[.][A-Za-z0-9]+(:[0-9]+){0,2}";

/// A path someone might ⌘-click: its text, and its line and column if it gave them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathRef {
    pub path: String,
    pub line: Option<usize>,
    pub col: Option<usize>,
}

/// `text` (as matched in the output) as a path with its line and column: trailing punctuation
/// dropped (`src/a.rs:4:` from a compiler, `(src/a.rs)` in a sentence); none when nothing of
/// a path is left.
pub fn path_ref(text: &str) -> Option<PathRef> {
    let text = trim_url(text.trim_start_matches(['(', '[', '<', '"', '\'']));
    let text = text.trim_end_matches([')', ']', '>', '"', '\'']);
    let mut parts = text.splitn(3, ':');
    let path = parts.next()?.trim_end_matches('.');
    let number = |p: Option<&str>| p.and_then(|n| n.parse::<usize>().ok());
    let (line, col) = (number(parts.next()), number(parts.next()));
    let named = path.chars().any(|c| c.is_ascii_alphanumeric());
    named.then(|| PathRef {
        path: path.to_string(),
        line,
        col: col.filter(|_| line.is_some()),
    })
}

/// Where path `text` points from folder `cwd`: `~/` is the home folder, an absolute path is
/// itself, anything else is under `cwd`. None for a relative path with no folder known.
pub fn resolve_path(text: &str, cwd: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(rest) = text.strip_prefix("~/") {
        return Some(home?.join(rest));
    }
    let path = Path::new(text);
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    Some(cwd?.join(path))
}

/// Finds the file path under a grid point (plain text only: OSC 8 links are `LinkFinder`'s).
pub struct PathFinder {
    regex: RegexSearch,
}

impl PathFinder {
    pub fn new() -> Self {
        Self {
            regex: RegexSearch::new(PATH_REGEX).expect("path regex is valid"),
        }
    }

    /// The path-looking text under `point`, its trailing punctuation dropped; `url` is that
    /// text (`path_ref` reads it). Whether the file exists is the caller's to check.
    pub fn find<L: EventListener>(&mut self, term: &Term<L>, point: Point) -> Option<Link> {
        let found = RegexIter::new(
            term.line_search_left(point),
            term.line_search_right(point),
            Direction::Right,
            term,
            &mut self.regex,
        )
        .find(|m| m.contains(&point))?;
        let (start, mut end) = (*found.start(), *found.end());
        let text = term.bounds_to_string(start, end);
        let kept = trim_url(&text);
        path_ref(kept)?;
        let trimmed = text.chars().count() - kept.chars().count();
        if trimmed > 0 {
            end = end.sub(term, Boundary::Grid, trimmed);
        }
        if point > end {
            return None;
        }
        Some(Link {
            url: kept.to_string(),
            start,
            end,
        })
    }
}

/// Trim trailing `. , : ; (` and unbalanced `)` (Zed's `sanitize_url_punctuation`).
pub(crate) fn trim_url(text: &str) -> &str {
    let mut url = text;
    loop {
        let Some(last) = url.chars().last() else {
            return url;
        };
        let strip = match last {
            '.' | ',' | ':' | ';' | '(' => true,
            ')' => url.matches(')').count() > url.matches('(').count(),
            _ => false,
        };
        if !strip {
            return url;
        }
        url = &url[..url.len() - last.len_utf8()];
    }
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
