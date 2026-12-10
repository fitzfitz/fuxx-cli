//! Code references for "Ask the agent" (M11ag): what a file-tab selection becomes as a chip
//! label and as the text the agent (or the clipboard) gets. Pure: no GPUI, no I/O.

use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::file_tab::{Doc, Pos};
use fuxx_text::diff::rows::{DiffRow, RowKind};
use fuxx_text::markdown::reader as md_reader;
use fuxx_text::row_map::Half;

/// A reference is too long to ask past this many lines ...
pub const ASK_MAX_LINES: usize = 500;
/// ... or this many bytes.
pub const ASK_MAX_BYTES: usize = 64 * 1024;

/// Whether a body of `lines` lines and `bytes` bytes is past the cap.
pub fn too_long_for(lines: usize, bytes: usize) -> bool {
    lines > ASK_MAX_LINES || bytes > ASK_MAX_BYTES
}

/// Which lines a reference names (1-based, inclusive). `Removed` names lines of the old text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeLines {
    Lines { first: usize, last: usize },
    Removed { first: usize, last: usize },
}

/// Where Ask goes: the agent named on the bar, or nowhere (copy only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskTo {
    Agent(&'static str),
    CopyOnly,
}

impl Default for AskTo {
    fn default() -> Self {
        AskTo::Agent("claude")
    }
}

/// Some code and where it is. `path` is as the tab shows it, `real` the file it stands for when
/// that differs (a link); `body` has no `\r` and keeps its tabs.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeRef {
    pub path: PathBuf,
    pub real: Option<PathBuf>,
    pub lines: CodeLines,
    pub fence: Option<String>,
    pub body: String,
}

impl CodeRef {
    /// The chip's label: the file name and the lines, with an en dash.
    pub fn label(&self) -> String {
        let name = self.path.file_name().map_or_else(
            || self.path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        match self.lines {
            CodeLines::Lines { first, last } if first == last => format!("{name}:{first}"),
            CodeLines::Lines { first, last } => format!("{name}:{first}\u{2013}{last}"),
            CodeLines::Removed { first, last } if first == last => {
                format!("{name} (removed, was {first})")
            }
            CodeLines::Removed { first, last } => {
                format!("{name} (removed, was {first}\u{2013}{last})")
            }
        }
    }

    /// The text's first line: `shown` and the lines, with an ASCII hyphen.
    pub fn header(&self, shown: &str) -> String {
        match self.lines {
            CodeLines::Lines { first, last } if first == last => format!("{shown}:{first}"),
            CodeLines::Lines { first, last } => format!("{shown}:{first}-{last}"),
            CodeLines::Removed { first, last } if first == last => {
                format!("{shown} (removed, was {first})")
            }
            CodeLines::Removed { first, last } => {
                format!("{shown} (removed, was {first}-{last})")
            }
        }
    }

    /// What the agent receives: the header, then the code in a fence: one backtick longer than
    /// the longest run of backticks in the code, and never under three, so code with a fence
    /// of its own (Markdown) does not close it early.
    pub fn text(&self, shown: &str) -> String {
        let (mut longest, mut run) = (0, 0);
        for c in self.body.chars() {
            run = if c == '`' { run + 1 } else { 0 };
            longest = longest.max(run);
        }
        let fence = "`".repeat((longest + 1).max(3));
        format!(
            "{}\n{fence}{}\n{}\n{fence}",
            self.header(shown),
            self.fence.as_deref().unwrap_or(""),
            self.body
        )
    }

    /// Past the cap: more than `ASK_MAX_LINES` lines or `ASK_MAX_BYTES` bytes.
    pub fn too_long(&self) -> bool {
        // `split`, not `lines()`: a blank last line is a line.
        too_long_for(self.body.split('\n').count(), self.body.len())
    }

    /// The same file and lines (what makes two chips one).
    pub fn same_place(&self, other: &CodeRef) -> bool {
        self.path == other.path && self.lines == other.lines
    }
}

/// The 0-based, inclusive lines a selection from `a` to `b` touches (either order), clamped to
/// `last`. A selection ending at column 0 of a line still takes that line.
pub fn whole_lines(a: Pos, b: Pos, last: usize) -> (usize, usize) {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    (lo.line.min(last), hi.line.min(last))
}

/// The reference for a selection in a file tab's text; None when it is empty. Every line from
/// the first to the last is taken, a folded stretch's hidden lines too.
pub fn file_ref(path: &Path, real: Option<&Path>, doc: &Doc, a: Pos, b: Pos) -> Option<CodeRef> {
    if a == b {
        return None;
    }
    let (first, last) = whole_lines(a, b, doc.lines.len().saturating_sub(1));
    let body = (first..=last)
        .map(|i| doc.line(i))
        .collect::<Vec<_>>()
        .join("\n");
    Some(CodeRef {
        path: path.to_path_buf(),
        real: real.map(Path::to_path_buf),
        lines: CodeLines::Lines {
            first: first + 1,
            last: last + 1,
        },
        fence: fence_lang(doc.syntax.as_deref(), path),
        body,
    })
}

/// The diff rows a selection over rows `first..=last` takes: those on `half`'s side (side by
/// side; both sides unified), not a Gap, not in a held (folded or closed) stretch.
pub fn diff_rows_kept<'a>(
    rows: &'a [DiffRow],
    held: &'a [Range<usize>],
    half: Option<Half>,
    first: usize,
    last: usize,
) -> impl Iterator<Item = usize> + 'a {
    let on = move |r: &DiffRow| match r.kind {
        RowKind::Same => true,
        RowKind::Removed => half != Some(Half::New),
        RowKind::Added => half != Some(Half::Old),
        RowKind::Gap => false,
    };
    let last = last.min(rows.len().saturating_sub(1));
    (first..=last)
        .filter(move |&i| rows.get(i).is_some_and(on) && !held.iter().any(|h| h.contains(&i)))
}

/// The reference for a selection in Diff mode (unified, or one `half` side by side); None when
/// no row is kept.
#[allow(clippy::too_many_arguments)]
pub fn diff_ref(
    path: &Path,
    real: Option<&Path>,
    doc: &Doc,
    rows: &[DiffRow],
    held: &[Range<usize>],
    half: Option<Half>,
    a: Pos,
    b: Pos,
) -> Option<CodeRef> {
    let (first, last) = whole_lines(a, b, rows.len().saturating_sub(1));
    let kept: Vec<usize> = diff_rows_kept(rows, held, half, first, last).collect();
    let marker = |kind| match kind {
        RowKind::Added => '+',
        RowKind::Removed => '-',
        _ => ' ',
    };
    let body = kept
        .iter()
        .map(|&i| format!("{}{}", marker(rows[i].kind), doc.line(i)))
        .collect::<Vec<_>>()
        .join("\n");
    let span = |side: fn(&DiffRow) -> Option<usize>| {
        let mut nums = kept.iter().filter_map(|&i| side(&rows[i]));
        let first = nums.next()?;
        let (lo, hi) = nums.fold((first, first), |(lo, hi), n| (lo.min(n), hi.max(n)));
        Some((lo, hi))
    };
    let lines = match (span(|r| r.new), span(|r| r.old)) {
        (Some((first, last)), _) => CodeLines::Lines { first, last },
        (None, Some((first, last))) => CodeLines::Removed { first, last },
        (None, None) => return None,
    };
    Some(CodeRef {
        path: path.to_path_buf(),
        real: real.map(Path::to_path_buf),
        lines,
        fence: Some("diff".into()),
        body,
    })
}

/// The fence's language: the syntax's name lowercased when it is one word of letters, digits,
/// `+` or `#`; else the extension lowercased; none for plain text or no extension.
pub fn fence_lang(syntax: Option<&str>, path: &Path) -> Option<String> {
    if syntax == Some("Plain Text") {
        return None;
    }
    if let Some(name) = syntax
        && !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '+' | '#'))
    {
        return Some(name.to_lowercase());
    }
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    (!ext.is_empty()).then_some(ext)
}

/// The path the agent is told: relative to `cwd` when `path` (else `real`) is strictly inside
/// it, else `path` whole.
pub fn agent_path(path: &Path, real: Option<&Path>, cwd: &Path) -> String {
    let inside = |p: &Path| {
        p.strip_prefix(cwd)
            .ok()
            .filter(|rest| !rest.as_os_str().is_empty())
            .map(|rest| rest.display().to_string())
    };
    inside(path)
        .or_else(|| real.and_then(inside))
        .unwrap_or_else(|| path.display().to_string())
}

/// The copied text: the reference with the path as `md_reader::shown_path` shows it.
pub fn copy_text(code: &CodeRef, rel: Option<&Path>, home: Option<&Path>) -> String {
    code.text(&md_reader::shown_path(rel, &code.path, home))
}

#[cfg(test)]
#[path = "code_ask_tests.rs"]
mod tests;
