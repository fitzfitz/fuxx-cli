//! A placeholder in its cells.

/// A placeholder in `cols` cells: whole when it fits, else cut with "…" in the last cell;
/// nothing when there's no room.
#[test]
fn a_placeholder_fits_its_cells_with_an_ellipsis() {
    use super::fit_words;
    assert_eq!(fit_words("Type a command", 20), "Type a command");
    assert_eq!(fit_words("Type a command", 14), "Type a command");
    assert_eq!(fit_words("Type a command", 8), "Type a \u{2026}");
    assert_eq!(fit_words("Ask éé", 5), "Ask \u{2026}");
    assert_eq!(fit_words("Type", 1), "\u{2026}");
    assert_eq!(fit_words("Type", 0), "");
}
