//! What each Discord dispatch means to the core, from the recorded payloads (`tests/fixtures/discord`).

use super::*;
use crate::{CardId, ChatId, Kind, ThreadId, UserId};
use serde_json::{Value, json};
use std::collections::HashMap;

const GUILD: u64 = 1_200_000_000_000_000_001;
const CHANNEL: u64 = 1_300_000_000_000_000_001;
const THREAD: u64 = 1_300_000_000_000_000_002;
const YOU: u64 = 1_100_000_000_000_000_002;

macro_rules! fixture {
    ($name:literal) => {{
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/discord/",
            $name,
            ".json"
        ));
        let payload: Value = serde_json::from_str(text).expect("JSON");
        (
            payload["t"].as_str().expect("a name").to_string(),
            payload["d"].clone(),
        )
    }};
}

fn paired() -> Seen {
    Seen {
        paired_channel: Some(CHANNEL),
        paired_guild: Some(GUILD),
        bot_user: 1_100_000_000_000_000_001,
        ready_guilds: vec![GUILD],
        threads: HashMap::from([(THREAD, CHANNEL)]),
        now: 1_800_000_000,
    }
}

fn read(name: &str, data: &Value, at: &Seen) -> Option<Read> {
    incoming_of(name, data, at)
}

#[test]
fn a_message_in_a_thread_is_text_for_its_tab() {
    let (name, d) = fixture!("message_create");
    let got = read(&name, &d, &paired()).expect("read");
    assert_eq!(got.answer, None);
    let i = got.incoming;
    assert_eq!(
        (i.chat, i.user, i.thread),
        (
            ChatId(CHANNEL as i64),
            UserId(YOU),
            Some(ThreadId(THREAD as i64))
        )
    );
    assert_eq!(i.kind, Kind::Text("run the tests".into()));
    assert_eq!(
        i.date,
        crate::discord::wire::snowflake_secs(1_400_000_000_000_000_001)
    );
    assert!(i.threads_on);
}

#[test]
fn a_message_in_the_channel_has_no_thread() {
    let (name, mut d) = fixture!("message_create");
    d["channel_id"] = json!(CHANNEL.to_string());
    let i = read(&name, &d, &paired()).expect("read").incoming;
    assert_eq!((i.chat, i.thread), (ChatId(CHANNEL as i64), None));
}

#[test]
fn bots_other_channels_and_files() {
    let (name, d) = fixture!("message_create");
    let mut bot = d.clone();
    bot["author"]["bot"] = json!(true);
    assert!(read(&name, &bot, &paired()).is_none(), "a bot's message");
    let mut elsewhere = d.clone();
    elsewhere["channel_id"] = json!("1300000000000000077");
    assert!(
        read(&name, &elsewhere, &paired()).is_none(),
        "a thread of another channel"
    );
    let mut file = d.clone();
    file["content"] = json!("");
    file["attachments"] = json!([{"id": "1"}]);
    assert_eq!(
        read(&name, &file, &paired()).expect("read").incoming.kind,
        Kind::NotText
    );
    let (name, d) = fixture!("message_update");
    assert_eq!(
        read(&name, &d, &paired()).expect("read").incoming.kind,
        Kind::Edited
    );
    let mut preview = d.clone();
    preview["edited_timestamp"] = Value::Null;
    assert!(
        read(&name, &preview, &paired()).is_none(),
        "a link preview added by Discord isn't an edit"
    );
}

#[test]
fn while_pairing_a_message_anywhere_is_read() {
    let (name, mut d) = fixture!("message_create");
    d["channel_id"] = json!("1300000000000000077");
    let unpaired = Seen {
        paired_channel: None,
        paired_guild: None,
        ..paired()
    };
    let i = read(&name, &d, &unpaired).expect("read").incoming;
    assert_eq!(
        (i.chat, i.thread),
        (ChatId(1_300_000_000_000_000_077), None)
    );
}

#[test]
fn a_tap_and_a_command_are_answered() {
    let (name, d) = fixture!("interaction_button");
    let got = read(&name, &d, &paired()).expect("read");
    assert_eq!(
        got.incoming.kind,
        Kind::Tap {
            tap: "1500000000000000001:interaction-token-1".into(),
            card: CardId(7),
            choice: 1,
        }
    );
    assert_eq!(got.incoming.thread, Some(ThreadId(THREAD as i64)));
    assert_eq!(
        got.answer,
        Some(Answer::Tap {
            id: 1_500_000_000_000_000_001,
            token: "interaction-token-1".into(),
        })
    );
    let (name, d) = fixture!("interaction_command");
    let got = read(&name, &d, &paired()).expect("read");
    assert_eq!(got.incoming.kind, Kind::Text("/model opus".into()));
    assert_eq!(
        got.answer,
        Some(Answer::Command {
            id: 1_500_000_000_000_000_002,
            token: "interaction-token-2".into(),
            line: "/model opus".into(),
        })
    );
}

#[test]
fn someone_joining_and_another_server() {
    let (name, d) = fixture!("guild_member_add");
    let i = read(&name, &d, &paired()).expect("read").incoming;
    assert_eq!(
        (i.chat, i.user, i.kind),
        (
            ChatId(CHANNEL as i64),
            UserId(1_100_000_000_000_000_003),
            Kind::Joined
        )
    );
    let (name, d) = fixture!("guild_create");
    assert!(
        read(&name, &d, &paired()).is_none(),
        "the paired server itself"
    );
    let mut other = d.clone();
    other["id"] = json!("1200000000000000099");
    let i = read(&name, &other, &paired()).expect("read").incoming;
    assert_eq!(
        (i.chat, i.kind),
        (ChatId(1_200_000_000_000_000_099), Kind::AddedElsewhere)
    );
    let unpaired = Seen {
        paired_channel: None,
        paired_guild: None,
        ..paired()
    };
    assert!(
        read(&name, &other, &unpaired).is_none(),
        "while pairing, check_place names other servers"
    );
}

#[test]
fn system_messages_are_not_read_as_text() {
    let (name, d) = fixture!("message_create");
    for (kind, content) in [(18, "my own thread"), (4, "new channel name"), (6, "")] {
        let mut system = d.clone();
        system["type"] = json!(kind);
        system["content"] = json!(content);
        assert!(read(&name, &system, &paired()).is_none(), "type {kind}");
    }
    let mut reply = d.clone();
    reply["type"] = json!(19);
    assert!(
        matches!(
            read(&name, &reply, &paired())
                .expect("a reply")
                .incoming
                .kind,
            Kind::Text(_)
        ),
        "a reply is a message"
    );
}
