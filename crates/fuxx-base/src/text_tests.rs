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

#[test]
fn one_line_has_no_breaks_of_any_kind() {
    assert_eq!(one_line("  a\r\n\tb\u{2028}c\u{85}\u{7}d  "), "a b c d");
    assert_eq!(one_line("\n \t"), "");
}

#[test]
fn a_fence_is_longer_than_any_inside_it() {
    for (body, fence) in [
        ("let x = 1;", "```"),
        ("a `b` c", "```"),
        ("```rust\n```", "````"),
        ("````` and ```", "``````"),
    ] {
        assert_eq!(fence_for(body), fence, "{body}");
    }
}

#[test]
fn base64_vectors() {
    // RFC 4648's test vectors, and the empty input.
    for (plain, coded) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(plain.as_bytes()), coded, "{plain:?}");
        assert_eq!(from_base64(coded).as_deref(), Some(plain.as_bytes()));
        let bare = coded.trim_end_matches('=');
        assert_eq!(from_base64(bare).as_deref(), Some(plain.as_bytes()));
    }
    assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+", "the + and / digits");
    assert_eq!(from_base64("+//+"), Some(vec![0xfb, 0xff, 0xfe]));
    assert_eq!(from_base64("-__-"), Some(vec![0xfb, 0xff, 0xfe]));
    for wrong in ["Zm9v!", "Z", "Zm9vY", "Zm 9v", "Zg==Zg=="] {
        assert_eq!(from_base64(wrong), None, "{wrong}");
    }
}
