//! Files dropped on the terminal: typed as their shell-escaped paths, as macOS terminals do. Must not: read the files.

use super::TerminalView;
use gpui::Context;
use std::path::PathBuf;

impl TerminalView {
    /// Paths dropped on the terminal (batch 3, chore 5): typed, shell-escaped, space apart, as
    /// what you type (it snaps to the bottom).
    pub fn drop_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let text = typed_paths(paths);
        if text.is_empty() {
            return;
        }
        self.user_typed();
        self.paste(&text, cx);
    }
}

/// A path as a shell reads it when typed (a drop on a terminal, as macOS terminals do): every
/// character a shell would take for something else escaped with a backslash; one with a
/// control character (a newline) single-quoted instead.
fn shell_escaped(path: &str) -> String {
    if path.chars().any(char::is_control) {
        return fuxx_base::shell::sh_quote(path);
    }
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        let plain = c.is_alphanumeric()
            || matches!(c, '_' | '-' | '.' | '/' | ',' | ':' | '+' | '@' | '%' | '=');
        if !plain {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// What a drop of `paths` on a terminal types: each shell-escaped, apart by spaces, a space
/// after.
fn typed_paths(paths: &[PathBuf]) -> String {
    let words: Vec<String> = paths
        .iter()
        .map(|p| shell_escaped(&p.to_string_lossy()))
        .collect();
    if words.is_empty() {
        return String::new();
    }
    format!("{} ", words.join(" "))
}

#[cfg(test)]
#[path = "dropped_tests.rs"]
mod tests;
