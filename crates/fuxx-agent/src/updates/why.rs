//! The one line a failed update shows, picked from what the updater printed.

use crate::agent_activity_checks::strip_ansi;

/// What an updater that failed said: npm's first error line that is a sentence (its last one only names a log file),
/// else the last line that isn't empty.
pub fn why(stdout: &str, stderr: &str) -> String {
    let (out, err) = (strip_ansi(stdout), strip_ansi(stderr));
    let npm = err
        .lines()
        .filter_map(|line| line.trim().strip_prefix("npm error "))
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .find(|words| words.len() >= SENTENCE);
    if let Some(words) = npm {
        // `notarget`, `network`… name the kind of error before the sentence.
        let kind = words[0].chars().all(|c| c.is_ascii_lowercase());
        return words[usize::from(kind)..].join(" ");
    }
    let last = |text: &str| {
        let line = text.lines().map(str::trim).rfind(|l| !l.is_empty());
        line.map(str::to_string)
    };
    last(&err)
        .or_else(|| last(&out))
        .unwrap_or_else(|| "it gave no reason".into())
}

/// Words that make an npm error line a sentence rather than a code.
const SENTENCE: usize = 4;

#[cfg(test)]
#[path = "why_tests.rs"]
mod tests;
