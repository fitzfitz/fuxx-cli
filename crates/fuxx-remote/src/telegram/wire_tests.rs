//! Telegram's updates read as what fuxx takes: words, taps, things it doesn't take, people joining, the bot added
//! elsewhere; service messages and other bots ignored.

use super::*;
use crate::{CardId, ChatId, Incoming, Kind, ThreadId, UserId};
use frankenstein::updates::Update;

const BOT: u64 = 123_456_789;
const PAIRED: Option<ChatId> = Some(ChatId(-1_001_234_567_890));

const CHAT: &str = r#"{"id":-1001234567890,"type":"supergroup","title":"fuxx","is_forum":true}"#;
const ME: &str = r#"{"id":42,"is_bot":false,"first_name":"Me"}"#;

fn update(kind: &str, body: &str) -> Update {
    serde_json::from_str(&format!(r#"{{"update_id":1,"{kind}":{body}}}"#)).expect("an update")
}

fn message(extra: &str) -> String {
    format!(r#"{{"message_id":5,"from":{ME},"date":2000000,"chat":{CHAT}{extra}}}"#)
}

fn read(kind: &str, body: &str) -> Option<Incoming> {
    incoming(update(kind, body), BOT, PAIRED)
}

#[test]
fn an_update_message_becomes_incoming() {
    let got = read(
        "message",
        &message(r#","message_thread_id":7,"is_topic_message":true,"text":"fix the tests""#),
    );
    assert_eq!(
        got,
        Some(Incoming {
            chat: ChatId(-1_001_234_567_890),
            user: UserId(42),
            thread: Some(ThreadId(7)),
            date: 2_000_000,
            threads_on: true,
            kind: Kind::Text("fix the tests".into()),
        })
    );
}

#[test]
fn a_message_in_general_has_no_topic() {
    // A reply in General carries the replied message's id as its thread, but isn't a topic message.
    let got = read(
        "message",
        &message(r#","message_thread_id":3,"text":"/list""#),
    )
    .expect("incoming");
    assert_eq!(got.thread, None);
}

#[test]
fn a_callback_query_becomes_a_tap() {
    let msg = message(r#","message_thread_id":7,"is_topic_message":true,"text":"Permission: rm""#);
    let body =
        format!(r#"{{"id":"cb1","from":{ME},"message":{msg},"chat_instance":"x","data":"3:1"}}"#);
    let got = read("callback_query", &body).expect("incoming");
    assert_eq!(got.thread, Some(ThreadId(7)));
    assert_eq!(
        got.kind,
        Kind::Tap {
            tap: "cb1".into(),
            card: CardId(3),
            choice: 1
        }
    );
}

#[test]
fn a_tap_with_foreign_data_is_a_tap_on_no_card() {
    let body = format!(r#"{{"id":"cb2","from":{ME},"chat_instance":"x","data":"hello"}}"#);
    let got = read("callback_query", &body).expect("incoming");
    assert_eq!(
        got.kind,
        Kind::Tap {
            tap: "cb2".into(),
            card: CardId(0),
            choice: 0
        }
    );
}

#[test]
fn a_photo_or_sticker_is_not_text() {
    let photo = message(r#","photo":[{"file_id":"f","file_unique_id":"u","width":1,"height":1}]"#);
    assert_eq!(read("message", &photo).map(|i| i.kind), Some(Kind::NotText));
    let sticker = message(
        r#","sticker":{"file_id":"f","file_unique_id":"u","type":"regular","width":1,"height":1,"is_animated":false,"is_video":false}"#,
    );
    assert_eq!(
        read("message", &sticker).map(|i| i.kind),
        Some(Kind::NotText)
    );
}

#[test]
fn a_service_message_is_ignored() {
    assert_eq!(
        read("message", &message(r#","forum_topic_closed":{}"#)),
        None
    );
}

#[test]
fn an_edited_message_is_edited() {
    let edited = message(r#","edit_date":2000100,"text":"fix the tests, please""#);
    assert_eq!(
        read("edited_message", &edited).map(|i| i.kind),
        Some(Kind::Edited)
    );
}

#[test]
fn new_chat_members_is_joined() {
    let other = r#"{"id":99,"is_bot":false,"first_name":"Them"}"#;
    let joined = message(&format!(r#","new_chat_members":[{other}]"#));
    assert_eq!(read("message", &joined).map(|i| i.kind), Some(Kind::Joined));
    // The bot itself being added isn't someone joining.
    let me_bot = format!(r#"{{"id":{BOT},"is_bot":true,"first_name":"fuxx"}}"#);
    assert_eq!(
        read(
            "message",
            &message(&format!(r#","new_chat_members":[{me_bot}]"#))
        ),
        None
    );
}

fn member_update(chat: &str, old: &str, new: &str, user: &str) -> String {
    format!(
        r#"{{"chat":{chat},"from":{ME},"date":1,"old_chat_member":{{"status":"{old}","user":{user}}},"new_chat_member":{{"status":"{new}","user":{user}}}}}"#
    )
}

#[test]
fn a_chat_member_joining_is_joined() {
    let other = r#"{"id":99,"is_bot":false,"first_name":"Them"}"#;
    let got = read("chat_member", &member_update(CHAT, "left", "member", other));
    assert_eq!(got.map(|i| i.kind), Some(Kind::Joined));
    assert_eq!(
        read("chat_member", &member_update(CHAT, "member", "left", other)),
        None
    );
}

#[test]
fn my_chat_member_in_another_chat_is_added_elsewhere() {
    let me_bot = format!(r#"{{"id":{BOT},"is_bot":true,"first_name":"fuxx"}}"#);
    let other_chat = r#"{"id":-1009,"type":"supergroup","title":"other"}"#;
    let got = read(
        "my_chat_member",
        &member_update(other_chat, "left", "member", &me_bot),
    )
    .expect("incoming");
    assert_eq!((got.chat, got.kind), (ChatId(-1009), Kind::AddedElsewhere));
    // In the paired group it's just the bot being set up.
    assert_eq!(
        read(
            "my_chat_member",
            &member_update(CHAT, "left", "member", &me_bot)
        ),
        None
    );
    // Removed from another chat: nothing to leave.
    assert_eq!(
        read(
            "my_chat_member",
            &member_update(other_chat, "member", "left", &me_bot)
        ),
        None
    );
}

#[test]
fn other_bots_are_ignored() {
    let bot_msg = format!(
        r#"{{"message_id":5,"from":{{"id":7,"is_bot":true,"first_name":"Other"}},"date":1,"chat":{CHAT},"text":"hi"}}"#
    );
    assert_eq!(read("message", &bot_msg), None);
}
