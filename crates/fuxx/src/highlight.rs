//! Syntax colours for read-only file tabs (M11g): file-size limits and a syntect highlighter whose
//! theme is built from the fuxx terminal theme, so file colours follow the chosen theme.

use crate::color::{MARK_MIN, ensure_contrast};
use alacritty_terminal::vte::ansi::Rgb;
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;
use syntect::highlighting::{
    Color, HighlightIterator, HighlightState, ScopeSelectors, StyleModifier, ThemeItem,
    ThemeSettings,
};
use syntect::parsing::{ParseState, ScopeStack, ScopeStackOp, SyntaxReference, SyntaxSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viewable {
    Text,
    PlainTooLarge,
    Refuse,
}

/// Over this many bytes a file is shown as plain text, without colours.
pub(crate) const PLAIN_ABOVE: u64 = 2 * 1024 * 1024;
/// Over this many bytes a file is not opened at all.
pub(crate) const REFUSE_ABOVE: u64 = 20 * 1024 * 1024;

/// How a file may be shown, from its size and the first bytes (at most 8 KB): a NUL byte there
/// means binary.
pub fn classify(len: u64, head: &[u8]) -> Viewable {
    if len > REFUSE_ABOVE || head.contains(&0) {
        Viewable::Refuse
    } else if len > PLAIN_ABOVE {
        Viewable::PlainTooLarge
    } else {
        Viewable::Text
    }
}

/// The colours code is drawn in (Arch 2a): a theme's foreground, background and 16-colour palette.
/// The app builds it from its theme (`Theme::code_colors`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodeColors {
    pub foreground: Rgb,
    pub background: Rgb,
    pub palette: [Rgb; 16],
}

/// The syntax definitions and the colour theme. Loading the syntaxes takes tens of milliseconds, so
/// call `load` off the UI thread.
pub struct Highlighter {
    /// Shared by every theme's highlighter (`with_theme`): loaded once.
    syntaxes: Arc<SyntaxSet>,
    theme: syntect::highlighting::Theme,
    foreground: Rgb,
}

/// The scopes that name a block's opener (M11ah): a line with one pushed is a named line.
const NAMED_SCOPES: &str = "entity.name.function, entity.name.class, entity.name.type, \
     entity.name.struct, entity.name.enum, entity.name.trait, entity.name.impl, \
     entity.name.module, entity.name.namespace, entity.name.section, markup.heading";

/// A byte range within one line, and its colour.
pub type Span = (std::ops::Range<usize>, Rgb);

/// A text coloured: each line's spans, and the lines that name something (a function, a type, a
/// heading...), ascending.
pub struct Coloured {
    pub spans: Vec<Vec<Span>>,
    pub named: Vec<usize>,
}

impl Highlighter {
    /// Blocking: loads the bundled syntaxes (the `extra_newlines` set, for line-by-line use).
    pub fn load(theme: &CodeColors) -> Highlighter {
        Highlighter {
            syntaxes: Arc::new(two_face::syntax::extra_newlines()),
            theme: syntect_theme(theme),
            foreground: theme.foreground,
        }
    }

    /// The same syntaxes (shared, not loaded again) in `theme`'s colours. Cheap: for a theme
    /// change while other highlights still use this one.
    pub fn with_theme(&self, theme: &CodeColors) -> Highlighter {
        Highlighter {
            syntaxes: self.syntaxes.clone(),
            theme: syntect_theme(theme),
            foreground: theme.foreground,
        }
    }

    /// The syntax for `path` (by extension, then by file name, then by `first_line`), if any.
    fn find_syntax(&self, path: &Path, first_line: &str) -> Option<&SyntaxReference> {
        let by_ext = path
            .extension()
            .and_then(|e| e.to_str())
            .and_then(|e| self.syntaxes.find_syntax_by_extension(e));
        // Files with no extension (`Makefile`, `Dockerfile`) are registered by name.
        let by_name = || {
            path.file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| self.syntaxes.find_syntax_by_extension(n))
        };
        by_ext
            .or_else(by_name)
            .or_else(|| self.syntaxes.find_syntax_by_first_line(first_line))
    }

    /// The name of the syntax `colour` would use for this file (the same lookup), or
    /// `"Plain Text"` when there is none.
    pub fn syntax_name(&self, path: &Path, first_line: &str) -> String {
        self.find_syntax(path, first_line)
            .map_or_else(|| "Plain Text".to_string(), |s| s.name.clone())
    }

    /// M11ai: `text` (a fenced code block's) coloured as the syntax `lang` names (its
    /// extension or its name, any case: `find_syntax_by_token`), one `Vec` of spans per line;
    /// `None` when no syntax has that name.
    pub fn highlight_lang(&self, lang: &str, text: &str) -> Option<Vec<Vec<Span>>> {
        let syntax = self.syntaxes.find_syntax_by_token(lang)?;
        Some(self.colour_with(syntax, text).spans)
    }

    /// One `Vec` of spans per line (a line keeps its `\n`, so the ranges cover every byte), and
    /// the lines that name something: after each scope pushed, the stack is matched against
    /// `NAMED_SCOPES`. The syntax is found by file extension, then by the first line; otherwise
    /// the text is plain (nothing named). An empty text is one empty line.
    pub fn colour(&self, path: &Path, text: &str) -> Coloured {
        if text.is_empty() {
            return Coloured {
                spans: vec![Vec::new()],
                named: Vec::new(),
            };
        }
        let first_line = text.split_inclusive('\n').next().unwrap_or("");
        let Some(syntax) = self.find_syntax(path, first_line) else {
            return Coloured {
                spans: text
                    .split_inclusive('\n')
                    .map(|l| vec![(0..l.len(), self.foreground)])
                    .collect(),
                named: Vec::new(),
            };
        };
        self.colour_with(syntax, text)
    }

    /// `text` coloured line by line as `syntax` (`colour`'s and `highlight_lang`'s loop).
    fn colour_with(&self, syntax: &SyntaxReference, text: &str) -> Coloured {
        let highlighter = syntect::highlighting::Highlighter::new(&self.theme);
        let mut colours = HighlightState::new(&highlighter, ScopeStack::new());
        let mut parse = ParseState::new(syntax);
        // The scopes open, kept here as well: the colours' own copy is private.
        let mut stack = ScopeStack::new();
        let names = ScopeSelectors::from_str(NAMED_SCOPES).expect("a valid scope selector");
        let (mut spans_by_line, mut named) = (Vec::new(), Vec::new());
        for (i, line) in text.split_inclusive('\n').enumerate() {
            let Ok(ops) = parse.parse_line(line, &self.syntaxes) else {
                // A parse error: show the line plain.
                spans_by_line.push(vec![(0..line.len(), self.foreground)]);
                continue;
            };
            let mut names_something = false;
            for (_, op) in &ops {
                if stack.apply(op).is_ok()
                    && matches!(op, ScopeStackOp::Push(_))
                    && !names_something
                {
                    names_something = names.does_match(stack.as_slice()).is_some();
                }
            }
            if names_something {
                named.push(i);
            }
            let mut spans: Vec<Span> = Vec::new();
            let mut at = 0;
            for (style, piece) in HighlightIterator::new(&mut colours, &ops, line, &highlighter) {
                let c = style.foreground;
                let rgb = Rgb {
                    r: c.r,
                    g: c.g,
                    b: c.b,
                };
                let end = at + piece.len();
                match spans.last_mut() {
                    Some((r, prev)) if *prev == rgb => r.end = end,
                    _ => spans.push((at..end, rgb)),
                }
                at = end;
            }
            spans_by_line.push(spans);
        }
        Coloured {
            spans: spans_by_line,
            named,
        }
    }
}

fn color(c: Rgb) -> Color {
    Color {
        r: c.r,
        g: c.g,
        b: c.b,
        a: 0xff,
    }
}

/// A syntect theme whose colours are the fuxx theme's own: comments bright-black, strings green,
/// keywords and storage magenta, constants and numbers yellow, functions blue, types cyan, invalid
/// red, everything else the foreground.
pub fn syntect_theme(theme: &CodeColors) -> syntect::highlighting::Theme {
    let p = &theme.palette;
    let rules: [(&str, Rgb); 9] = [
        ("comment", p[8]),
        ("string", p[2]),
        ("keyword, storage", p[5]),
        ("constant, constant.numeric", p[3]),
        ("entity.name.function, support.function", p[4]),
        (
            "entity.name.type, entity.name.class, support.type, support.class",
            p[6],
        ),
        ("entity.name.tag, markup.heading", p[4]),
        ("invalid", p[1]),
        ("variable.parameter", theme.foreground),
    ];
    syntect::highlighting::Theme {
        name: Some("fuxx".to_string()),
        author: None,
        settings: ThemeSettings {
            foreground: Some(color(theme.foreground)),
            background: Some(color(theme.background)),
            ..ThemeSettings::default()
        },
        scopes: rules
            .iter()
            .map(|(scope, rgb)| ThemeItem {
                scope: ScopeSelectors::from_str(scope).expect("a valid scope selector"),
                style: StyleModifier {
                    // Pushed to 3:1 on the background, hue kept (a light theme's bright-black
                    // comment would otherwise vanish).
                    foreground: Some(color(ensure_contrast(*rgb, theme.background, MARK_MIN))),
                    ..StyleModifier::default()
                },
            })
            .collect(),
    }
}

#[cfg(test)]
#[path = "highlight_tests.rs"]
mod tests;
