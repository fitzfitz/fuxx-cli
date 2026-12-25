//! The ⌘K palette's fuzzy matcher (M11j). Pure: no GPUI, no I/O.

use std::ops::Range;

pub const EXACT: i32 = 1000;
pub const PREFIX: i32 = 50;
pub const NAME_BONUS: i32 = 8;
pub const LOOSE: i32 = 1;
pub const NUMBER: i32 = 2000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub score: i32,
    /// Char indices into the text, sorted and unique.
    pub positions: Vec<usize>,
}

const LETTER: i32 = 16;
const WORD_START: i32 = 24;
const RUN: i32 = 16;
const GAP_CAP: i32 = 12;
const LEAD_CAP: i32 = 8;
const NEG: i32 = i32::MIN;

fn eq_ci(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

fn is_word_start(text: &[char], j: usize) -> bool {
    if j == 0 {
        return true;
    }
    let prev = text[j - 1];
    " /-_.:(".contains(prev) || (prev.is_lowercase() && text[j].is_uppercase())
}

/// Whether `word` is a subsequence of `text` (case-insensitive): the O(n) check before a word's
/// placement, so a text that can't match skips it.
fn is_subsequence(word: &[char], text: &str) -> bool {
    let mut letters = word.iter().peekable();
    for c in text.chars() {
        match letters.peek() {
            None => break,
            Some(&&w) if eq_ci(w, c) => {
                letters.next();
            }
            Some(_) => {}
        }
    }
    letters.peek().is_none()
}

/// Best placement of one word as a subsequence of `text`: DP over (word letter, text char),
/// O(word * text) with a constant-size gap window plus a running prefix maximum. `letter[j]` is
/// what a letter matched at `j` scores. Returns the score and the char positions.
fn place_word(word: &[char], text: &[char], letter: &[i32]) -> Option<(i32, Vec<usize>)> {
    let (q, n) = (word.len(), text.len());
    if q == 0 || q > n {
        return None;
    }
    // Row `i` of the table is `dp[i * n..(i + 1) * n]` (one buffer, not one per row).
    let mut dp = vec![NEG; q * n];
    let mut from = vec![usize::MAX; q * n];
    for j in 0..n {
        if eq_ci(word[0], text[j]) {
            dp[j] = letter[j] - (j as i32).min(LEAD_CAP);
        }
    }
    for i in 1..q {
        let (done, rest) = dp.split_at_mut(i * n);
        let prev_row = &done[(i - 1) * n..];
        let row = &mut rest[..n];
        let from_row = &mut from[i * n..(i + 1) * n];
        // Best (score, index) over k <= j - 14, whose gap penalty is the cap for every k.
        let mut far: (i32, usize) = (NEG, usize::MAX);
        for j in i..n {
            if j >= 14 {
                let k = j - 14;
                if prev_row[k] != NEG && prev_row[k] > far.0 {
                    far = (prev_row[k], k);
                }
            }
            if !eq_ci(word[i], text[j]) {
                continue;
            }
            let mut best = (NEG, usize::MAX);
            if far.0 != NEG {
                best = (far.0 - GAP_CAP, far.1);
            }
            for (k, &prev) in prev_row
                .iter()
                .enumerate()
                .take(j)
                .skip(j.saturating_sub(13))
            {
                if prev == NEG {
                    continue;
                }
                let adj = if k + 1 == j {
                    RUN
                } else {
                    -((j - k - 1) as i32).min(GAP_CAP)
                };
                if prev + adj > best.0 {
                    best = (prev + adj, k);
                }
            }
            if best.0 != NEG {
                row[j] = best.0 + letter[j];
                from_row[j] = best.1;
            }
        }
    }
    let (mut j, mut score) = (usize::MAX, NEG);
    for (k, &v) in dp[(q - 1) * n..].iter().enumerate() {
        if v > score {
            score = v;
            j = k;
        }
    }
    if score == NEG {
        return None;
    }
    let mut positions = vec![0; q];
    for i in (0..q).rev() {
        positions[i] = j;
        if i > 0 {
            j = from[i * n + j];
        }
    }
    Some((score, positions))
}

fn match_words(query: &str, text: &str, name_from: Option<usize>) -> Option<Match> {
    let words: Vec<Vec<char>> = query
        .split_whitespace()
        .map(|w| w.chars().collect())
        .collect();
    if words.is_empty() {
        return Some(Match {
            score: 0,
            positions: Vec::new(),
        });
    }
    // Most paths can't match: they skip the placement (and its buffers) altogether.
    if !words.iter().all(|w| is_subsequence(w, text)) {
        return None;
    }
    let chars: Vec<char> = text.chars().collect();
    // What a letter matched at each char scores, the same for every word.
    let letter: Vec<i32> = (0..chars.len())
        .map(|j| {
            let bonus = match name_from {
                Some(from) if j >= from => NAME_BONUS,
                _ => 0,
            };
            LETTER
                + bonus
                + if is_word_start(&chars, j) {
                    WORD_START
                } else {
                    0
                }
        })
        .collect();
    let mut score = 0;
    let mut positions = Vec::new();
    for w in &words {
        let (s, p) = place_word(w, &chars, &letter)?;
        score += s;
        positions.extend(p);
    }
    positions.sort_unstable();
    positions.dedup();
    let trimmed: Vec<char> = query.trim().chars().collect();
    if chars.len() >= trimmed.len() && trimmed.iter().zip(&chars).all(|(a, b)| eq_ci(*a, *b)) {
        score += PREFIX;
        if chars.len() == trimmed.len() {
            score += EXACT;
        }
    }
    Some(Match { score, positions })
}

/// Fuzzy-match `query` against `text` (an item's main text). `None` when some word of the query
/// is not a subsequence. A blank query matches everything with score 0 and no highlights.
pub fn fuzzy(query: &str, text: &str) -> Option<Match> {
    match_words(query, text, None)
}

/// As `fuzzy`, for a path from the root: every matched letter after the last `/` gains
/// `NAME_BONUS`, so the file name outranks its directories.
pub fn fuzzy_path(query: &str, rel: &str) -> Option<Match> {
    let name_from = rel
        .chars()
        .enumerate()
        .filter(|(_, c)| *c == '/')
        .last()
        .map_or(0, |(i, _)| i + 1);
    match_words(query, rel, Some(name_from))
}

/// Loose match: every word of `query` is a substring (case-insensitive) of some string in `rest`.
pub fn loose(query: &str, rest: &[&str]) -> bool {
    let rest: Vec<String> = rest.iter().map(|r| r.to_lowercase()).collect();
    query
        .split_whitespace()
        .all(|w| rest.iter().any(|r| r.contains(&w.to_lowercase())))
}

/// Byte ranges of the chars at `positions` (sorted char indices); adjacent chars merge.
pub fn byte_ranges(text: &str, positions: &[usize]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut wanted = positions.iter().copied().peekable();
    for (ci, (bi, c)) in text.char_indices().enumerate() {
        let Some(&next) = wanted.peek() else { break };
        if next != ci {
            continue;
        }
        wanted.next();
        let end = bi + c.len_utf8();
        match out.last_mut() {
            Some(last) if last.end == bi => last.end = end,
            _ => out.push(bi..end),
        }
    }
    out
}

/// A plain filter's query (the host picker, the file tree, the help lists): lowercased once, then
/// found in each row without a `String` per row (each row's letters lowercase as they are read).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Needle {
    lower: String,
}

impl Needle {
    pub fn new(query: &str) -> Self {
        Self {
            lower: query.to_lowercase(),
        }
    }

    /// Whether the query is empty (every row matches).
    pub fn is_empty(&self) -> bool {
        self.lower.is_empty()
    }

    /// Whether `hay` holds the query, ignoring case.
    pub fn in_text(&self, hay: &str) -> bool {
        self.is_empty() || hay.char_indices().any(|(i, _)| self.leads(&hay[i..]))
    }

    /// Whether `hay` starts with the query, ignoring case.
    pub fn starts(&self, hay: &str) -> bool {
        self.is_empty() || self.leads(hay)
    }

    /// Whether `hay`, lowercased letter by letter, begins with the query.
    fn leads(&self, hay: &str) -> bool {
        let mut letters = hay.chars().flat_map(char::to_lowercase);
        self.lower.chars().all(|want| letters.next() == Some(want))
    }
}

#[cfg(test)]
#[path = "fuzzy_tests.rs"]
mod tests;
