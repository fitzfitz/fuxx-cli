//! Text helpers shared by the app and the cores: `plain_text` (no control characters), `cut` (at most
//! so many characters, an ellipsis last), `one_line`, `fence_for` (what a block of code goes in).

/// `text` without terminal control sequences, for printing page-derived text: every control
/// character goes (C0 including ESC, DEL, and C1 such as U+009B) except `\n` and `\t`, so a page
/// can't retitle a session, raise a notification or clear the screen through what we print.
pub fn plain_text(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

/// `text` cut to `max` characters, the last an ellipsis (shared: the agent activity view's titles,
/// traces and chips, the question card's summaries).
pub fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut t: String = text.chars().take(max - 1).collect();
    t.push('…');
    t
}

/// `text` on one line: runs of whitespace and control characters become one space.
pub fn one_line(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The Markdown fence for a block holding `body`: one backtick longer than the longest run of them in it, and never under
/// three, so a fence of its own doesn't close it early.
pub fn fence_for(body: &str) -> String {
    let (mut longest, mut run) = (0, 0);
    for c in body.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    "`".repeat((longest + 1).max(3))
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
