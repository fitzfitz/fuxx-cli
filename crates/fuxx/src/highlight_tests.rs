use super::*;

const MB: u64 = 1024 * 1024;

#[test]
fn classify_size_boundaries() {
    assert_eq!(classify(2 * MB, b"x"), Viewable::Text);
    assert_eq!(classify(2 * MB + 1, b"x"), Viewable::PlainTooLarge);
    assert_eq!(classify(20 * MB, b"x"), Viewable::PlainTooLarge);
    assert_eq!(classify(20 * MB + 1, b"x"), Viewable::Refuse);
    assert_eq!(classify(0, b""), Viewable::Text);
}

#[test]
fn classify_nul_in_head_refuses() {
    assert_eq!(classify(10, b"\0abc"), Viewable::Refuse);
    let mut head = vec![b'a'; 8192];
    head[8191] = 0;
    assert_eq!(classify(8192, &head), Viewable::Refuse);
    assert_eq!(classify(8192, &vec![b'a'; 8192]), Viewable::Text);
}
