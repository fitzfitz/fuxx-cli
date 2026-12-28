use super::is_typed_text;

#[test]
fn only_typed_text_sparks() {
    for typed in [&b"a"[..], "ß".as_bytes(), b" ", b"abc"] {
        assert!(is_typed_text(typed), "{typed:?}");
    }
    for not in [
        &b""[..],
        b"\r",
        b"\t",
        b"\x1b[D",
        b"\x03",
        b"\x7f",
        b"\x1bb",
    ] {
        assert!(!is_typed_text(not), "{not:?}");
    }
}
