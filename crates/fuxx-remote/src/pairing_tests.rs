//! Pairing: the one-time code and what binds fuxx to one person in one group.

use super::*;
use crate::{ChatId, Incoming, Kind, RemoteError, UserId};

fn says(text: &str, forum: bool) -> Incoming {
    Incoming {
        chat: ChatId(-100_123),
        user: UserId(42),
        thread: None,
        date: 1_000,
        threads_on: forum,
        kind: Kind::Text(text.into()),
    }
}

#[test]
fn pair_code_reads_fly_and_four_digits() {
    let text = PairCode::new([0x12, 0x34], 0).text();
    assert_eq!(text.len(), 8);
    assert!(text.starts_with("FLY-"));
    assert!(text[4..].chars().all(|c| c.is_ascii_digit()), "{text}");
}

#[test]
fn pair_codes_cover_low_numbers_with_leading_zeros() {
    // 0x0007 = 7 → "FLY-0007".
    assert_eq!(PairCode::new([0, 7], 0).text(), "FLY-0007");
}

#[test]
fn pair_code_expires_after_ten_minutes() {
    let code = PairCode::new([0, 7], 1_000);
    assert!(code.live(1_000 + CODE_LIFETIME - 1));
    assert!(!code.live(1_000 + CODE_LIFETIME));
    assert_eq!(CODE_LIFETIME, 600);
}

#[test]
fn pairing_needs_a_forum() {
    let code = PairCode::new([0, 7], 1_000);
    assert_eq!(
        try_pair(&code, &says("FLY-0007", false), 1_001),
        Some(Err(RemoteError::ThreadsOff))
    );
}

#[test]
fn pairing_binds_the_sender_and_the_group() {
    let code = PairCode::new([0, 7], 1_000);
    let paired = try_pair(&code, &says(" fly-0007 ", true), 1_001);
    assert_eq!(
        paired,
        Some(Ok(Pairing {
            chat: ChatId(-100_123),
            user: UserId(42),
            app: crate::ChatKind::Telegram,
        }))
    );
}

#[test]
fn anything_but_the_live_code_is_not_pairing() {
    let code = PairCode::new([0, 7], 1_000);
    assert_eq!(try_pair(&code, &says("FLY-0008", true), 1_001), None);
    assert_eq!(try_pair(&code, &says("hello", true), 1_001), None);
    assert_eq!(
        try_pair(&code, &says("FLY-0007", true), 1_000 + CODE_LIFETIME),
        None
    );
}
