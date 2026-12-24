//! After a fresh session, what was sent while the Gateway was away is read back over REST, once.

use super::*;
use crate::discord::fake::FakeRest;
use crate::discord::read::Seen;
use crate::{ChatId, Kind};
use serde_json::json;
use std::collections::HashMap;

fn message(id: u64, bot: bool) -> serde_json::Value {
    json!({"id": id.to_string(), "channel_id": "4000", "guild_id": "3000",
           "author": {"id": if bot { "111" } else { "222" }, "bot": bot}, "content": format!("m{id}")})
}

#[test]
fn catch_up_skips_what_was_seen() {
    // Discord lists newest first; 11 is the last one seen, 13 is the bot's own.
    let rest = FakeRest::answering(&[(
        "GET",
        "/channels/4000/messages?after=11",
        200,
        json!([
            message(13, true),
            message(12, false),
            message(11, false),
            message(10, false)
        ]),
    )]);
    let at = Seen {
        paired_channel: Some(4000),
        paired_guild: Some(3000),
        bot_user: 111,
        ready_guilds: vec![3000],
        threads: HashMap::new(),
        now: 0,
    };
    let got = catch_up(&rest, &[4000], 11, &at).expect("caught up");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].0, 12);
    assert_eq!(
        (got[0].1.chat, &got[0].1.kind),
        (ChatId(4000), &Kind::Text("m12".into()))
    );
    assert_eq!(
        rest.calls()[0].path,
        "/channels/4000/messages?after=11&limit=100"
    );
}

#[test]
fn a_deleted_thread_is_skipped() {
    let rest = FakeRest::answering(&[
        (
            "GET",
            "/channels/4001/messages",
            404,
            json!({"code": 10003}),
        ),
        (
            "GET",
            "/channels/4000/messages",
            200,
            json!([message(12, false)]),
        ),
    ]);
    let at = Seen {
        paired_channel: Some(4000),
        bot_user: 111,
        ..Seen::default()
    };
    let got = catch_up(&rest, &[4000, 4001], 11, &at).expect("caught up");
    assert_eq!(got.len(), 1);
}

#[test]
fn more_than_a_page_is_read_page_by_page() {
    let page: Vec<serde_json::Value> = (12..112).rev().map(|id| message(id, false)).collect();
    let rest = FakeRest::answering(&[
        ("GET", "/channels/4000/messages?after=11&", 200, json!(page)),
        (
            "GET",
            "/channels/4000/messages?after=111&",
            200,
            json!([message(112, false)]),
        ),
    ]);
    let at = Seen {
        paired_channel: Some(4000),
        bot_user: 111,
        ..Seen::default()
    };
    let got = catch_up(&rest, &[4000], 11, &at).expect("caught up");
    assert_eq!(got.len(), 101);
    assert_eq!(got.last().map(|(id, _)| *id), Some(112));
    assert_eq!(rest.calls().len(), 2, "a short page is the last");
}
