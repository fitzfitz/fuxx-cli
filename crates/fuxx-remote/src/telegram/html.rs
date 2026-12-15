//! The agent's markdown as Telegram shows it (chore after M11bh, 2026-12-15): read with fuxx's own reader
//! (`fuxx_text::markdown`) and written in Telegram's HTML subset (`b i code pre a blockquote`), or as plain text when
//! Telegram refuses the formatting. Fitted to Telegram's limit on what a person sees (tags don't count), cut at a
//! character with every open tag closed and `…` after. Headings are bold lines, bullets `•`, a table a fixed-width
//! block, a rule `———`; a link that isn't a web address is its text.

use crate::RemoteError;
use fuxx_text::markdown::{self, Align, Md, Span};

/// `md` as Telegram HTML, at most `max` characters seen.
pub(crate) fn html(md: &str, max: usize) -> String {
    render(md, max, true)
}

/// `md` as plain text (the same blocks, no tags, nothing escaped), at most `max` characters.
pub(crate) fn plain_text(md: &str, max: usize) -> String {
    render(md, max, false)
}

/// Telegram refused a message's formatting.
pub(crate) fn refused_formatting(e: &RemoteError) -> bool {
    matches!(e, RemoteError::Api { code: 400, about } if about.to_lowercase().contains("can't parse entities"))
}

fn render(md: &str, max: usize, html: bool) -> String {
    let mut w = Writer::new(max, html);
    let mut last: Option<&Md> = None;
    let blocks = markdown::parse(md);
    for block in &blocks {
        if let Some(prev) = last {
            w.text(if tight(prev, block) { "\n" } else { "\n\n" });
        }
        block_into(&mut w, block);
        last = Some(block);
    }
    w.finish()
}

/// One newline after a heading and between list items; a blank line otherwise.
fn tight(prev: &Md, next: &Md) -> bool {
    matches!(prev, Md::Heading(..)) || (is_item(prev) && is_item(next))
}

fn is_item(block: &Md) -> bool {
    matches!(
        block,
        Md::Bullet(_) | Md::Numbered(..) | Md::Task(..) | Md::Nested(..)
    )
}

fn block_into(w: &mut Writer, block: &Md) {
    match block {
        Md::Para(spans) => spans_into(w, spans),
        Md::Heading(_, spans) => {
            w.open("b", "");
            spans_into(w, spans);
            w.close();
        }
        Md::Bullet(spans) => {
            w.text("• ");
            spans_into(w, spans);
        }
        Md::Numbered(n, spans) => {
            w.text(&format!("{n}. "));
            spans_into(w, spans);
        }
        Md::Task(done, spans) => {
            w.text(if *done { "☑ " } else { "☐ " });
            spans_into(w, spans);
        }
        Md::Nested(level, inner) => {
            w.text(&"  ".repeat(usize::from(*level)));
            block_into(w, inner);
        }
        Md::Code { lang, text } => {
            w.open("pre", "");
            match lang.as_deref().filter(|l| !l.is_empty()) {
                Some(lang) => {
                    w.open(
                        "code",
                        &format!(" class=\"language-{}\"", escape(lang, true)),
                    );
                    w.text(text.trim_end_matches('\n'));
                    w.close();
                }
                None => w.text(text.trim_end_matches('\n')),
            }
            w.close();
        }
        Md::Quote(inner) => {
            w.open("blockquote", "");
            for (i, b) in inner.iter().enumerate() {
                if i > 0 {
                    w.text("\n");
                }
                block_into(w, b);
            }
            w.close();
        }
        Md::Table { align, head, rows } => {
            w.open("pre", "");
            w.text(&table(align, head, rows));
            w.close();
        }
        Md::Rule => w.text("———"),
    }
}

fn spans_into(w: &mut Writer, spans: &[Span]) {
    for span in spans {
        match span {
            Span::Text(t) => w.text(t),
            Span::Code(t) => w.wrapped("code", t),
            Span::Bold(t) => w.wrapped("b", t),
            Span::Italic(t) => w.wrapped("i", t),
            Span::Link { text, url } => w.link(text, url),
            Span::Image { alt, .. } => w.text(alt),
            Span::LinkedImage { alt, url, .. } => w.link(alt, url),
        }
    }
}

/// A table's cells as aligned plain-text columns, `|` between them.
fn table(align: &[Align], head: &[Vec<Span>], rows: &[Vec<Vec<Span>>]) -> String {
    let lines: Vec<Vec<String>> = std::iter::once(head)
        .chain(rows.iter().map(Vec::as_slice))
        .map(|row| row.iter().map(|cell| flat(cell)).collect())
        .collect();
    let columns = lines.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|c| {
            lines
                .iter()
                .filter_map(|l| l.get(c))
                .map(|s| s.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    lines
        .iter()
        .map(|line| {
            let cells: Vec<String> = (0..columns)
                .map(|c| {
                    let cell = line.get(c).map_or("", String::as_str);
                    let pad = widths[c].saturating_sub(cell.chars().count());
                    match align.get(c) {
                        Some(Align::Right) => format!("{}{cell}", " ".repeat(pad)),
                        Some(Align::Center) => {
                            format!("{}{cell}{}", " ".repeat(pad / 2), " ".repeat(pad - pad / 2))
                        }
                        _ => format!("{cell}{}", " ".repeat(pad)),
                    }
                })
                .collect();
            cells.join(" | ").trim_end().to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A cell's words without their styling.
fn flat(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| match s {
            Span::Text(t) | Span::Code(t) | Span::Bold(t) | Span::Italic(t) => t.as_str(),
            Span::Link { text, .. } => text.as_str(),
            Span::Image { alt, .. } | Span::LinkedImage { alt, .. } => alt.as_str(),
        })
        .collect()
}

/// A web address Telegram can open.
fn is_web(url: &str) -> bool {
    ["http://", "https://", "tg://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
}

fn escape(text: &str, quotes: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if quotes => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// Writes tags and text, counting what a person sees; once the limit is reached the text is cut, nothing more is
/// written, and `finish` closes every open tag and adds `…`.
struct Writer {
    html: bool,
    out: String,
    open: Vec<&'static str>,
    seen: usize,
    max: usize,
    cut: bool,
}

impl Writer {
    fn new(max: usize, html: bool) -> Writer {
        Writer {
            html,
            out: String::new(),
            open: Vec::new(),
            seen: 0,
            max,
            cut: false,
        }
    }

    fn open(&mut self, tag: &'static str, attrs: &str) {
        if self.cut {
            return;
        }
        if self.html {
            self.out.push_str(&format!("<{tag}{attrs}>"));
        }
        self.open.push(tag);
    }

    fn close(&mut self) {
        if self.cut {
            return;
        }
        if let (Some(tag), true) = (self.open.pop(), self.html) {
            self.out.push_str(&format!("</{tag}>"));
        }
    }

    fn wrapped(&mut self, tag: &'static str, text: &str) {
        self.open(tag, "");
        self.text(text);
        self.close();
    }

    fn link(&mut self, text: &str, url: &str) {
        match (is_web(url), self.html) {
            (true, true) => {
                self.open("a", &format!(" href=\"{}\"", escape(url, true)));
                self.text(text);
                self.close();
            }
            (true, false) if text != url => self.text(&format!("{text} ({url})")),
            _ => self.text(text),
        }
    }

    fn text(&mut self, text: &str) {
        if self.cut {
            return;
        }
        let count = text.chars().count();
        let fits = self.seen + count <= self.max.saturating_sub(1);
        let kept: String = if fits {
            text.to_string()
        } else {
            self.cut = true;
            let room = self.max.saturating_sub(1).saturating_sub(self.seen);
            text.chars().take(room).collect()
        };
        self.seen += kept.chars().count();
        if self.html {
            self.out.push_str(&escape(&kept, false));
        } else {
            self.out.push_str(&kept);
        }
    }

    fn finish(mut self) -> String {
        if self.cut {
            while let Some(tag) = self.open.pop() {
                if self.html {
                    self.out.push_str(&format!("</{tag}>"));
                }
            }
            self.out.push('…');
        }
        self.out
    }
}

#[cfg(test)]
#[path = "html_tests.rs"]
mod tests;
