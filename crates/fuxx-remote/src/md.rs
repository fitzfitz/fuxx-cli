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

#[cfg(test)]
#[path = "md_tests.rs"]
mod tests;
