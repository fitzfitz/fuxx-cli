//! The Keychain gets the token on `security`'s stdin, never in its arguments.

use super::*;
use crate::Token;

const RAW: &str = "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw";

#[test]
fn security_gets_the_token_on_stdin() {
    let token = Token::parse(RAW).expect("a token");
    assert_eq!(SAVE_ARGS, ["-i"]);
    assert_eq!(
        save_script(&token),
        format!("add-generic-password -U -s fuxx.flying-fuxx -a telegram -w \"{RAW}\"\n")
    );
    for args in [&FIND_ARGS[..], &FORGET_ARGS[..]] {
        assert!(args.iter().all(|a| !a.contains("AAH")), "{args:?}");
        assert!(
            args.contains(&"fuxx.flying-fuxx") && args.contains(&"telegram"),
            "{args:?}"
        );
    }
}
