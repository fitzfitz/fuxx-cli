//! The chat apps fuxx speaks to and what each allows (M11bi).

use super::*;
use crate::{ChatId, Pairing, ThreadId, UserId};

#[test]
fn limits_per_app() {
    let d = Limits::of(ChatKind::Discord);
    assert_eq!(
        (d.long_output, d.typing_every_ms, d.name_max),
        (1900, 8000, 100)
    );
    let t = Limits::of(ChatKind::Telegram);
    assert_eq!(
        (t.long_output, t.typing_every_ms, t.name_max),
        (3500, 4000, 128)
    );
    assert_eq!(
        (ChatKind::Telegram.label(), ChatKind::Discord.label()),
        ("Telegram", "Discord")
    );
}

#[test]
fn a_pairing_saved_before_m11bi_reads_as_telegram() {
    let old: Pairing = serde_json::from_str(r#"{"chat":-100,"user":7}"#).expect("an old pairing");
    assert_eq!(old.app, ChatKind::Telegram);
    let discord = Pairing {
        chat: ChatId(5),
        user: UserId(7),
        app: ChatKind::Discord,
    };
    let text = serde_json::to_string(&discord).expect("saved");
    assert!(text.contains(r#""app":"discord""#), "{text}");
}

#[test]
fn thread_ids_hold_snowflakes() {
    let id = ThreadId(1_234_567_890_123_456_789);
    let back: ThreadId =
        serde_json::from_str(&serde_json::to_string(&id).expect("saved")).expect("read");
    assert_eq!(back, id);
}
