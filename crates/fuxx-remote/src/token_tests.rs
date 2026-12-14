//! A bot token: trimmed, checked, never printed.

use super::*;
use crate::RemoteError;

const RAW: &str = "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw";

#[test]
fn token_is_trimmed_and_checked() {
    let token = Token::parse(&format!("  {RAW}\n")).expect("a token");
    assert_eq!(token.secret(), RAW);
    assert_eq!(token.bot_id(), 123_456_789);
    for bad in [
        "abc",
        "",
        "123456789",
        "12:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw",
        "123456789:short",
        "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDs w",
    ] {
        assert_eq!(
            Token::parse(bad).err(),
            Some(RemoteError::BadToken),
            "{bad}"
        );
    }
}

#[test]
fn token_debug_is_redacted() {
    let token = Token::parse(RAW).expect("a token");
    let shown = format!("{token:?}");
    assert_eq!(shown, "Token(…)");
    assert!(!shown.contains("AAH"));
}
