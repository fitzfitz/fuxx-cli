//! The Keychain gets the token on `security`'s stdin, never in its arguments.

use super::*;
use crate::{ChatKind, Token};

const RAW: &str = "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw";

#[test]
fn security_gets_the_token_on_stdin() {
    let token = Token::parse(ChatKind::Telegram, RAW).expect("a token");
    assert_eq!(SAVE_ARGS, ["-i"]);
    assert_eq!(
        save_script(&token),
        format!("add-generic-password -U -s fuxx.flying-fuxx -a telegram -w \"{RAW}\"\n")
    );
    for args in [
        &find_args(ChatKind::Telegram)[..],
        &forget_args(ChatKind::Telegram)[..],
    ] {
        assert!(args.iter().all(|a| !a.contains("AAH")), "{args:?}");
        assert!(
            args.contains(&"fuxx.flying-fuxx") && args.contains(&"telegram"),
            "{args:?}"
        );
    }
}

#[test]
fn each_app_has_its_account() {
    let token = Token::parse(
        ChatKind::Discord,
        "MTEx.GaBcDe.abcdefghijklmnopqrstuvwxyz0123456789ABCD",
    )
    .expect("a token");
    assert!(save_script(&token).contains(" -a discord -w "));
    for args in [
        &find_args(ChatKind::Discord)[..],
        &forget_args(ChatKind::Discord)[..],
    ] {
        assert!(
            args.contains(&"discord") && !args.contains(&"telegram"),
            "{args:?}"
        );
        assert!(args.iter().all(|a| !a.contains("GaBcDe")), "{args:?}");
    }
}
