use super::*;

#[test]
fn plain_text_keeps_newlines_and_tabs() {
    assert_eq!(plain_text("a\tb\nc\u{1b}[0m\u{7}"), "a\tb\nc[0m");
}
