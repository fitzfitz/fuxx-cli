//! Line helpers shared by the file view and the text code (Arch 2a): the tab width and tab expansion,
//! the length past which a line counts as long, and thousands separators for counts. Pure.

/// How many spaces a tab shows as.
pub const TAB_WIDTH: usize = 4;

/// A line wider than this (cells) is shaped only where it is in sight, and found from its
/// checkpoints (one every `CHECKPOINT` cells), never scanned from its start each frame.
pub const LONG_LINE: usize = 1_000;

/// A line as shown: each tab as four spaces.
pub fn expand_tabs(line: &str) -> String {
    line.replace('\t', &" ".repeat(TAB_WIDTH))
}

/// `n` with commas between thousands.
pub fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
