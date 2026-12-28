//! A shell's output as the popover shows it (chore 16; M11bl): the end of its file, read off the UI thread, as plain
//! lines, and the words for a shell that has nothing to show. Must not: keep what it read, or read a whole file.

use std::path::Path;

use super::Shell;

/// How much of an output file's end is read for its last line.
pub const TAIL_BYTES: u64 = 4096;

/// How many lines an open row shows, and how much of the file's end is read for them.
pub const DETAIL_LINES: usize = 10;
pub const DETAIL_BYTES: u64 = 16 * 1024;

/// The longest line a row keeps, in characters (the row truncates it to its width).
pub(super) const LINE_MAX: usize = 200;

/// The end of an output file, as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileEnd {
    /// It isn't there, or can't be read.
    Gone,
    Empty,
    Text(String),
}

/// The last `bytes` of file `path` (blocking: run it off the UI thread).
pub fn read_end(path: &Path, bytes: u64) -> FileEnd {
    use std::io::{Read, Seek, SeekFrom};
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        file.seek(SeekFrom::Start(len.saturating_sub(bytes)))?;
        let mut end = Vec::new();
        file.take(bytes).read_to_end(&mut end)?;
        Ok(end)
    };
    match read() {
        Err(_) => FileEnd::Gone,
        Ok(end) if end.is_empty() => FileEnd::Empty,
        Ok(end) => FileEnd::Text(String::from_utf8_lossy(&end).into_owned()),
    }
}

/// An output's last `n` lines from its file's end, each as a terminal leaves it: after any `\r` rewrite (a progress
/// bar) and without terminal colours. The blank lines it ends in are dropped. A long line shows its start, or its
/// newest end while it is still being written.
pub fn last_lines(tail: &str, n: usize) -> Vec<String> {
    let unfinished = !tail.ends_with('\n');
    let mut lines: Vec<String> = tail
        .lines()
        .rev()
        .enumerate()
        .map(|(i, line)| {
            let line = plain(line);
            let past = line.chars().count().saturating_sub(LINE_MAX);
            let skipped = if unfinished && i == 0 { past } else { 0 };
            line.chars().skip(skipped).take(LINE_MAX).collect()
        })
        .skip_while(String::is_empty)
        .take(n)
        .collect();
    lines.reverse();
    lines
}

/// An output's last line with words, from its file's end.
pub fn last_line(tail: &str) -> Option<String> {
    let line = last_lines(tail, 1).pop()?;
    Some(line.trim_start().to_string())
}

/// `line` as a terminal leaves it.
fn plain(line: &str) -> String {
    let shown = line.trim_end_matches('\r').rsplit('\r').next();
    let plain = strip_colours(shown.unwrap_or(line));
    plain.trim_end().to_string()
}

/// `text` without its terminal escape sequences (`ESC [ … letter`, and a lone `ESC x`).
fn strip_colours(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if chars.next() == Some('[') {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() || c == '~' {
                    break;
                }
            }
        }
    }
    out
}

/// What an open row shows of its shell's output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detail {
    /// Its last lines (none: its file isn't read yet).
    Lines(Vec<String>),
    /// Nothing written so far.
    NothingYet,
    EndedEmpty,
    /// Its file is gone.
    Gone,
    /// The agent gives neither a file nor its lines.
    NotShared,
}

/// What to show of `shell`, whose file's end was read as `end` (none: it has no file, or wasn't read yet).
pub fn detail(shell: &Shell, end: Option<&FileEnd>) -> Detail {
    let known = || shell.last_line.iter().cloned().collect::<Vec<_>>();
    let lines = match end {
        Some(FileEnd::Gone) => return Detail::Gone,
        Some(FileEnd::Text(tail)) => last_lines(tail, DETAIL_LINES),
        Some(FileEnd::Empty) => Vec::new(),
        None if shell.output.is_none() && shell.last_line.is_none() => return Detail::NotShared,
        None => return Detail::Lines(known()),
    };
    match (lines.is_empty(), shell.running()) {
        (false, _) => Detail::Lines(lines),
        (true, true) => Detail::NothingYet,
        (true, false) => Detail::EndedEmpty,
    }
}

/// The words for a shell with no lines to show; `agent`: its name ("Gemini").
pub fn detail_words(detail: &Detail, agent: &str) -> Option<String> {
    match detail {
        Detail::Lines(_) => None,
        Detail::NothingYet => {
            Some("No output yet. This command may only write when it ends.".into())
        }
        Detail::EndedEmpty => Some("It ended without any output.".into()),
        Detail::Gone => Some("Its output file is gone.".into()),
        Detail::NotShared => Some(format!("{agent} doesn't share this command's output.")),
    }
}

#[cfg(test)]
#[path = "detail_tests.rs"]
mod tests;
