//! fuxx's own words as markdown that shows them exactly as written (chore after M11bh, 2026-12-15). Every `Out`
//! text is markdown: the agent's words pass as they are, and everything fuxx writes itself goes through `plain`, so
//! a tab title like `my_file_name`, a command like `rm *.tmp` or a task starting `1.` never turns into formatting.

/// `text` with every ASCII punctuation mark escaped (`\`), which the markdown reader shows as the mark itself.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 4);
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `text` as a code block, so its lines, indentation and blank lines show as they are; as `plain` when a line of it
/// would end the block early.
pub(crate) fn code(text: &str) -> String {
    if text.lines().any(|l| l.trim_start().starts_with("```")) {
        return plain(text);
    }
    format!("```\n{text}\n```")
}

#[cfg(test)]
#[path = "md_tests.rs"]
mod tests;
