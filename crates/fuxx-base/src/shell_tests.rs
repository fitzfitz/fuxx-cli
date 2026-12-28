//! The one way fuxx quotes a word for a shell.

use super::sh_quote;

#[test]
fn a_word_in_single_quotes_is_one_word() {
    assert_eq!(sh_quote(""), "''");
    assert_eq!(sh_quote("a b"), "'a b'");
    assert_eq!(sh_quote("it's"), r"'it'\''s'");
    assert_eq!(sh_quote("a\nb $x `y`"), "'a\nb $x `y`'");
}
