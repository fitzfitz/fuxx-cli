//! The tab's retry after a sign-in (M11aw review): only while its last message still meets the login error.

use super::awaits_login;
use fuxx_agent::agent_conversation::Item;

fn you(text: &str) -> Item {
    Item::You {
        text: text.into(),
        attachments: Vec::new(),
        id: None,
        taken: false,
        to: None,
    }
}

const HINT: &str = "Not logged in";

fn needs(error: &str) -> bool {
    error.contains(HINT)
}

#[test]
fn the_tab_retries_only_while_its_login_error_is_the_last_word() {
    let err = |e: &str| Item::Error(e.into());
    // The session failed as it opened, or the message met the error: it waits.
    assert!(awaits_login(&[err(HINT)], needs));
    assert!(awaits_login(&[you("hi"), err(HINT)], needs));
    // Another error, or none: nothing to retry.
    assert!(!awaits_login(&[you("hi"), err("Rate limited")], needs));
    assert!(!awaits_login(&[you("hi")], needs));
    assert!(!awaits_login(&[], needs));
    // You went on working after it (logged in another way): an old sign-in ending later doesn't retry.
    assert!(!awaits_login(&[you("hi"), err(HINT), you("next")], needs));
}
