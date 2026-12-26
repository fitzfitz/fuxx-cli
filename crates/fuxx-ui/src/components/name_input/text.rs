//! The one-line box's text rules: UTF-16 and UTF-8 offsets, a step by character or word, and what a
//! name may hold. Pure.

use std::ops::Range;

/// The byte offset of UTF-16 offset `utf16` in `s` (clamped to the end).
pub fn utf8_offset(s: &str, utf16: usize) -> usize {
    let mut count = 0;
    for (i, c) in s.char_indices() {
        if count >= utf16 {
            return i;
        }
        count += c.len_utf16();
    }
    s.len()
}

/// The UTF-16 offset of byte offset `utf8` in `s`.
pub fn utf16_offset(s: &str, utf8: usize) -> usize {
    s.char_indices()
        .take_while(|(i, _)| *i < utf8)
        .map(|(_, c)| c.len_utf16())
        .sum()
}

/// What an erasing key takes from `text`: the selection if there is one, else from the caret
/// (`selected`'s place) to where `to` goes from it (one character back, forward, or to the start).
pub(super) fn erase(
    text: &str,
    selected: &Range<usize>,
    to: fn(&str, usize) -> usize,
) -> Range<usize> {
    if !selected.is_empty() {
        return selected.clone();
    }
    let (caret, other) = (selected.start, to(text, selected.start));
    caret.min(other)..caret.max(other)
}

/// The character boundary before byte `i` of `s` (the start stays put).
pub fn prev_char(s: &str, i: usize) -> usize {
    s[..i].char_indices().next_back().map_or(0, |(j, _)| j)
}

/// The character boundary after byte `i` of `s` (the end stays put).
pub fn next_char(s: &str, i: usize) -> usize {
    s[i..].chars().next().map_or(i, |c| i + c.len_utf8())
}

/// Part of a word, for ⌥←/⌥→.
fn in_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// ⌥←: back over spaces and punctuation, then to the start of the word before them.
pub fn word_start(s: &str, i: usize) -> usize {
    let before = |j: usize| s[..j].chars().next_back();
    let mut j = i;
    while before(j).is_some_and(|c| !in_word(c)) {
        j = prev_char(s, j);
    }
    while before(j).is_some_and(in_word) {
        j = prev_char(s, j);
    }
    j
}

/// ⌥→: on over spaces and punctuation, then to the end of the word after them.
pub fn word_end(s: &str, i: usize) -> usize {
    let after = |j: usize| s[j..].chars().next();
    let mut j = i;
    while after(j).is_some_and(|c| !in_word(c)) {
        j = next_char(s, j);
    }
    while after(j).is_some_and(in_word) {
        j = next_char(s, j);
    }
    j
}

/// A name is one line: control characters (tab, newline) are dropped.
pub(super) fn printable(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

/// `text` as `filter` lets it stand, and where the caret at byte `caret` is in it. `filter` reads left to right: what
/// it makes of a text's start is the start of what it makes of the whole.
pub(super) fn through(filter: fn(&str) -> String, text: &str, caret: usize) -> (String, usize) {
    let all = filter(text);
    let before = filter(&text[..caret]).len().min(all.len());
    (all, before)
}
