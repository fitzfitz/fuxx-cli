//! A bot token: trimmed, checked, never printed.

use super::*;
use crate::{ChatKind, RemoteError};

const RAW: &str = "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw";

#[test]
fn token_is_trimmed_and_checked() {
    let token = Token::parse(ChatKind::Telegram, &format!("  {RAW}\n")).expect("a token");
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
            Token::parse(ChatKind::Telegram, bad).err(),
            Some(RemoteError::BadToken),
            "{bad}"
        );
    }
}

#[test]
fn token_debug_is_redacted() {
    let token = Token::parse(ChatKind::Telegram, RAW).expect("a token");
    let shown = format!("{token:?}");
    assert_eq!(shown, "Token(…)");
    assert!(!shown.contains("AAH"));
}

const DISCORD: &str = "MTEx.GaBcDe.abcdefghijklmnopqrstuvwxyz0123456789ABCD";

#[test]
fn discord_tokens() {
    let token = Token::parse(ChatKind::Discord, &format!(" {DISCORD} ")).expect("a token");
    assert_eq!(token.kind(), ChatKind::Discord);
    assert_eq!(token.bot_id(), 111);
    assert_eq!(token.secret(), DISCORD);
    assert!(!format!("{token:?}").contains("GaBcDe"));
    assert_eq!(
        Token::parse(ChatKind::Telegram, RAW).map(|t| t.kind()),
        Ok(ChatKind::Telegram)
    );
    assert_eq!(
        Token::parse(ChatKind::Discord, RAW).err(),
        Some(RemoteError::BadToken)
    );
    assert_eq!(
        Token::parse(ChatKind::Telegram, DISCORD).err(),
        Some(RemoteError::BadToken)
    );
    for bad in [
        "MTEx.GaBcDe",
        "MTEx..abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGH",
        "MTEx.GaBc.short",
        "MTEx.GaBcDe.abcdefghijklmnopqrstuvwxyz0123456789AB+D",
    ] {
        assert_eq!(
            Token::parse(ChatKind::Discord, bad).err(),
            Some(RemoteError::BadToken),
            "{bad}"
        );
    }
}
