use super::*;

#[test]
fn a_waiting_message_shows_its_start() {
    assert_eq!(glimpse("one\ntwo\n\nfour"), "one\ntwo\n\nfour");
    assert_eq!(
        glimpse("one\ntwo\n\nfour\nfive"),
        "one\ntwo\n\nfour\u{2026}"
    );
    assert_eq!(glimpse(&"\u{e9}".repeat(400)), "\u{e9}".repeat(400));
    let cut = glimpse(&"\u{e9}".repeat(401));
    assert_eq!(cut, format!("{}\u{2026}", "\u{e9}".repeat(400)));
}
