//! A word for a shell, quoted (Arch 4a: one rule, once written in six places). Must not: run a shell.

/// `s` as one word for `sh` or zsh, whatever is in it.
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
