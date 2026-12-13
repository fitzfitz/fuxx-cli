//! Text helpers shared by the app and the cores: `plain_text` (no control characters), `cut` (at most
//! so many characters, an ellipsis last).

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

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
