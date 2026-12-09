use super::*;

#[test]
fn a_long_command_folds_after_its_first_lines() {
    assert_eq!(
        fold_lines("a\nb\nc\nd\ne\nf\ng\nh", 6),
        ("a\nb\nc\nd\ne\nf".to_string(), 2)
    );
    assert_eq!(fold_lines("cargo test", 6), ("cargo test".to_string(), 0));
    let long = "x".repeat(400);
    assert_eq!(
        fold_lines(&long, 6),
        (long.clone(), 0),
        "one line: wrapped, not cut"
    );
    // Exactly `keep` lines (a trailing newline isn't a line): nothing hidden.
    assert_eq!(
        fold_lines("1\n2\n3\n4\n5\n6\n", 6),
        ("1\n2\n3\n4\n5\n6".to_string(), 0)
    );
}
