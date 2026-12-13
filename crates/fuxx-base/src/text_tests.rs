use super::*;

#[test]
fn plain_text_keeps_newlines_and_tabs() {
    assert_eq!(plain_text("a\tb\nc\u{1b}[0m\u{7}"), "a\tb\nc[0m");
}

#[test]
fn cut_keeps_short_text_and_ends_long_text_in_an_ellipsis() {
    assert_eq!(cut("abc", 3), "abc");
    assert_eq!(cut("abcdef", 4), "abc…");
}
