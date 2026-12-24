//! The Discord bot against a recording REST and a scripted Gateway: each `Out` as its REST calls, no pings, idle
//! threads reopened, buttons fitted to Discord's rows, pairing refusals, and `poll` answering taps and commands
//! before it hands them on.

use super::*;
use crate::discord::fake::{CHANNEL, FakeRest, FakeWire, GUILD, THREAD, dispatch, hello, ready};
use crate::{
    Button, CardId, ChatApp, ChatId, ChatKind, Done, Kind, MessageId, Out, Pairing, Place,
    RemoteError, Sent, ThreadId, Token, UserId,
};
use fuxx_base::ids::TabId;
use serde_json::{Value, json};
use std::time::Duration;

const PING: &str = "@everyone <@123> <@&456>";

fn token() -> Token {
    Token::parse(
        ChatKind::Discord,
        "MTEx.GaBcDe.abcdefghijklmnopqrstuvwxyz0123456789ABCD",
    )
    .expect("a token")
}

fn bot_with(rest: FakeRest, wire: FakeWire) -> DiscordBot<FakeRest> {
    let bot = DiscordBot::with_wire(
        rest,
        wire,
        token(),
        fuxx_base::test_temp::dir("discord-bot"),
        Duration::from_millis(30),
    );
    bot.set_pairing(Some(Pairing {
        chat: ChatId(4000),
        user: UserId(222),
        app: ChatKind::Discord,
    }))
    .expect("paired");
    bot
}

fn bot(rest: FakeRest) -> DiscordBot<FakeRest> {
    bot_with(rest, FakeWire::default())
}

fn run(bot: &DiscordBot<FakeRest>, out: &Out) -> Result<Done, RemoteError> {
    let sent = |_| {
        Some(Sent {
            message: MessageId(77),
            file: false,
            to: Place::Thread(ThreadId(4001)),
        })
    };
    bot.run(ChatId(4000), out, &sent)
}

fn post(to: Place, text: &str, buttons: Vec<Vec<Button>>) -> Out {
    Out::Post {
        to,
        text: text.into(),
        file: None,
        buttons,
        card: Some(CardId(3)),
    }
}

fn taps(n: u8) -> Vec<Button> {
    (0..n)
        .map(|choice| Button::Tap {
            label: format!("Option {choice}"),
            card: CardId(3),
            choice,
        })
        .collect()
}

fn calls(bot: &DiscordBot<FakeRest>) -> Vec<(String, String, Value)> {
    bot.rest()
        .calls()
        .into_iter()
        .map(|c| (c.method, c.path, c.body))
        .collect()
}

#[test]
fn make_thread_adds_you_to_it() {
    let b = bot(FakeRest::answering(&[(
        "POST",
        "/channels/4000/threads",
        201,
        json!({"id": "4001"}),
    )]));
    let made = run(
        &b,
        &Out::MakeThread {
            tab: TabId(1),
            name: "✈ docs · claude".into(),
        },
    );
    assert_eq!(made, Ok(Done::ThreadMade(ThreadId(4001))));
    assert_eq!(
        calls(&b),
        [
            (
                "POST".into(),
                "/channels/4000/threads".into(),
                json!({"name": "✈ docs · claude", "type": 11, "auto_archive_duration": 10_080})
            ),
            (
                "PUT".into(),
                "/channels/4001/thread-members/222".into(),
                Value::Null
            ),
        ]
    );
}

#[test]
fn rename_close_and_reopen_adds_you_again() {
    let b = bot(FakeRest::default());
    let thread = ThreadId(4001);
    run(
        &b,
        &Out::RenameThread {
            thread,
            name: "✈ api · codex".into(),
        },
    )
    .expect("renamed");
    run(&b, &Out::CloseThread { thread }).expect("closed");
    run(&b, &Out::ReopenThread { thread }).expect("reopened");
    assert_eq!(
        calls(&b),
        [
            (
                "PATCH".into(),
                "/channels/4001".into(),
                json!({"name": "✈ api · codex"})
            ),
            (
                "PATCH".into(),
                "/channels/4001".into(),
                json!({"archived": true, "locked": true})
            ),
            (
                "PATCH".into(),
                "/channels/4001".into(),
                json!({"archived": false, "locked": false})
            ),
            (
                "PUT".into(),
                "/channels/4001/thread-members/222".into(),
                Value::Null
            ),
        ]
    );
}

#[test]
fn posts_edits_typing_and_leaving() {
    let b = bot(FakeRest::default());
    let done = run(
        &b,
        &post(Place::Thread(ThreadId(4001)), "**done**", Vec::new()),
    );
    assert_eq!(
        done,
        Ok(Done::Posted(
            Some(CardId(3)),
            Sent {
                message: MessageId(900),
                file: false,
                to: Place::Thread(ThreadId(4001))
            }
        ))
    );
    run(&b, &post(Place::Main, "fuxx quit", Vec::new())).expect("posted");
    run(
        &b,
        &Out::EditCard {
            card: CardId(3),
            text: "Allowed".into(),
            buttons: Vec::new(),
        },
    )
    .expect("edited");
    run(
        &b,
        &Out::Typing {
            thread: ThreadId(4001),
        },
    )
    .expect("typing");
    run(&b, &Out::Leave { chat: ChatId(5000) }).expect("left");
    run(
        &b,
        &Out::Ack {
            tap: "9:tok".into(),
            text: None,
        },
    )
    .expect("nothing to say");
    let got = calls(&b);
    let paths: Vec<(&str, &str)> = got
        .iter()
        .map(|(m, p, _)| (m.as_str(), p.as_str()))
        .collect();
    assert_eq!(
        paths,
        [
            ("POST", "/channels/4001/messages"),
            ("POST", "/channels/4000/messages"),
            ("PATCH", "/channels/4001/messages/77"),
            ("POST", "/channels/4001/typing"),
            ("DELETE", "/users/@me/guilds/5000"),
        ]
    );
    assert_eq!(
        got[0].2["content"], "**done**",
        "markdown as written, never HTML"
    );
}

#[test]
fn a_file_goes_as_an_attachment() {
    let b = bot(FakeRest::default());
    let out = Out::Post {
        to: Place::Thread(ThreadId(4001)),
        text: "The answer is long, so it's attached.".into(),
        file: Some(("output.md".into(), "# long".into())),
        buttons: Vec::new(),
        card: None,
    };
    let done = run(&b, &out).expect("posted");
    assert!(matches!(done, Done::Posted(None, Sent { file: true, .. })));
    let call = &b.rest().calls()[0];
    assert_eq!(call.file.as_deref(), Some("output.md"));
    assert_eq!(
        call.body["attachments"],
        json!([{"id": 0, "filename": "output.md"}])
    );
    let left = std::fs::read_dir(fuxx_base::test_temp::dir("discord-bot")).map_or(0, |d| d.count());
    assert_eq!(left, 0, "the scratch file is removed");
}

#[test]
fn no_body_lets_a_mention_ping() {
    let b = bot(FakeRest::default());
    run(&b, &post(Place::Thread(ThreadId(4001)), PING, Vec::new())).expect("posted");
    run(
        &b,
        &Out::EditCard {
            card: CardId(3),
            text: PING.into(),
            buttons: Vec::new(),
        },
    )
    .expect("edited");
    run(
        &b,
        &Out::Ack {
            tap: "9:tok".into(),
            text: Some(PING.into()),
        },
    )
    .expect("acked");
    let got = calls(&b);
    assert_eq!(got[2].1, "/webhooks/111/tok");
    assert_eq!(got[2].2["flags"], 64, "only you see it");
    for (_, path, body) in got {
        assert_eq!(body["content"], PING, "{path}");
        assert_eq!(body["allowed_mentions"], json!({"parse": []}), "{path}");
    }
}

#[test]
fn a_post_into_an_idle_archived_thread_reopens_it() {
    let b = bot(FakeRest::answering(&[(
        "POST",
        "/channels/4001/messages",
        400,
        json!({"code": 50083}),
    )]));
    let done = run(&b, &post(Place::Thread(ThreadId(4001)), "hi", Vec::new()));
    assert!(matches!(done, Ok(Done::Posted(..))), "{done:?}");
    let paths: Vec<(String, String)> = calls(&b).into_iter().map(|(m, p, _)| (m, p)).collect();
    assert_eq!(
        paths,
        [
            ("POST".into(), "/channels/4001/messages".into()),
            ("PATCH".into(), "/channels/4001".into()),
            ("PUT".into(), "/channels/4001/thread-members/222".into()),
            ("POST".into(), "/channels/4001/messages".into()),
        ]
    );
}

#[test]
fn a_deleted_thread_and_channel_are_told_apart() {
    let b = bot(FakeRest::answering(&[
        (
            "POST",
            "/channels/4001/messages",
            404,
            json!({"code": 10003}),
        ),
        (
            "POST",
            "/channels/4000/messages",
            404,
            json!({"code": 10003}),
        ),
    ]));
    assert_eq!(
        run(&b, &post(Place::Thread(ThreadId(4001)), "hi", Vec::new())),
        Err(RemoteError::ThreadGone)
    );
    assert_eq!(
        run(&b, &post(Place::Main, "hi", Vec::new())),
        Err(RemoteError::ChannelGone)
    );
}

#[test]
fn buttons_fit_discords_rows() {
    let b = bot(FakeRest::default());
    run(&b, &post(Place::Main, "Pick one", vec![taps(7)])).expect("posted");
    let rows = calls(&b)[0].2["components"].clone();
    let sizes: Vec<usize> = rows
        .as_array()
        .expect("rows")
        .iter()
        .map(|r| r["components"].as_array().expect("buttons").len())
        .collect();
    assert_eq!(sizes, [5, 2]);
    assert_eq!(
        rows[0]["components"][1],
        json!({"type": 2, "style": 2, "label": "Option 1", "custom_id": "3:1"})
    );
    let many: Vec<Vec<Button>> = taps(26).into_iter().map(|b| vec![b]).collect();
    run(&b, &post(Place::Main, "Pick one", many)).expect("posted");
    let body = calls(&b)[1].2.clone();
    let count: usize = body["components"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|r| r["components"].as_array().expect("buttons").len())
        .sum();
    assert_eq!(count, 25);
    assert!(
        body["content"]
            .as_str()
            .expect("text")
            .ends_with("(more options at the Mac)")
    );
}

#[test]
fn a_threads_link_opens_it_in_discord() {
    let link = Button::Thread {
        label: "✈ docs".into(),
        thread: ThreadId(4001),
    };
    let b = bot(FakeRest::answering(&[(
        "GET",
        "/channels/4000",
        200,
        json!({"id": "4000", "type": 0, "guild_id": "3000"}),
    )]));
    run(&b, &post(Place::Main, "See", vec![vec![link]])).expect("posted");
    let posted = calls(&b)
        .into_iter()
        .find(|c| c.0 == "POST")
        .expect("the post");
    assert_eq!(
        posted.2["components"][0]["components"][0],
        json!({"type": 2, "style": 5, "label": "✈ docs", "url": "https://discord.com/channels/3000/4001"})
    );
}

/// The REST answers for a channel that pairs, with `change` applied.
fn pairable(change: &[(&str, &str, u16, Value)]) -> FakeRest {
    // Everything but Manage Threads (1 << 34) on @everyone; the bot's role adds it.
    let all = (1_u64 << 10) | (1 << 11) | (1 << 15) | (1 << 16) | (1 << 35) | (1 << 38);
    let mut script: Vec<(&str, &str, u16, Value)> = change.to_vec();
    script.extend([
        ("GET", "/channels/4000", 200, json!({"id": "4000", "type": 0, "guild_id": "3000", "permission_overwrites": []})),
        ("GET", "/guilds/3000?with_counts=true", 200, json!({"id": "3000", "name": "fuxx", "owner_id": "222", "approximate_member_count": 2,
            "roles": [{"id": "3000", "permissions": all.to_string()}, {"id": "7", "permissions": (1_u64 << 34).to_string()}]})),
        ("GET", "/users/@me/guilds", 200, json!([{"id": "3000", "name": "fuxx"}])),
        ("GET", "/guilds/3000/members/111", 200, json!({"roles": ["7"]})),
    ]);
    FakeRest::answering(&script)
}

#[test]
fn check_place_refusals() {
    assert_eq!(bot(pairable(&[])).check_place(ChatId(4000)), Ok(()));
    let voice = [(
        "GET",
        "/channels/4000",
        200,
        json!({"id": "4000", "type": 2, "guild_id": "3000"}),
    )];
    assert_eq!(
        bot(pairable(&voice)).check_place(ChatId(4000)),
        Err(RemoteError::NotTextChannel)
    );
    let crowd = [(
        "GET",
        "/guilds/3000?with_counts=true",
        200,
        json!({"id": "3000", "approximate_member_count": 3, "roles": []}),
    )];
    assert_eq!(
        bot(pairable(&crowd)).check_place(ChatId(4000)),
        Err(RemoteError::NotAlone)
    );
    let gaming = [(
        "GET",
        "/users/@me/guilds",
        200,
        json!([{"id": "3000", "name": "fuxx"}, {"id": "5000", "name": "Gaming"}]),
    )];
    assert_eq!(
        bot(pairable(&gaming)).check_place(ChatId(4000)),
        Err(RemoteError::OtherServers(vec!["Gaming".into()]))
    );
    let plain = [("GET", "/guilds/3000/members/111", 200, json!({"roles": []}))];
    assert_eq!(
        bot(pairable(&plain)).check_place(ChatId(4000)),
        Err(RemoteError::MissingPermission("Manage Threads".into()))
    );
    assert_eq!(
        bot(pairable(&[])).place_name(ChatId(4000)),
        Ok("fuxx".into())
    );
}

#[test]
fn commands_are_the_servers_own() {
    let b = bot(pairable(&[]));
    b.check_place(ChatId(4000)).expect("pairable");
    b.set_commands(ChatId(4000)).expect("set");
    b.clear_commands(ChatId(4000)).expect("cleared");
    let got = calls(&b);
    let (set, clear) = (&got[got.len() - 2], &got[got.len() - 1]);
    assert_eq!(
        (set.0.as_str(), set.1.as_str()),
        ("PUT", "/applications/111/guilds/3000/commands")
    );
    let names: Vec<&str> = set
        .2
        .as_array()
        .expect("commands")
        .iter()
        .map(|c| c["name"].as_str().expect("a name"))
        .collect();
    assert_eq!(names, crate::MENU.map(|(name, _)| name));
    let model = set
        .2
        .as_array()
        .expect("commands")
        .iter()
        .find(|c| c["name"] == "model")
        .expect("model");
    assert_eq!(
        model["options"],
        json!([{"type": 3, "name": "name", "description": "Which one", "required": false}])
    );
    assert_eq!(clear.2, json!([]));
}

fn tap_and_command() -> FakeWire {
    let member = json!({"user": {"id": "222", "username": "you"}});
    FakeWire::playing(&[
        hello(),
        ready(&[GUILD]),
        dispatch(
            "GUILD_CREATE",
            2,
            json!({"id": GUILD, "name": "fuxx", "channels": [{"id": CHANNEL, "type": 0}],
            "threads": [{"id": THREAD, "type": 11, "parent_id": CHANNEL}]}),
        ),
        dispatch(
            "INTERACTION_CREATE",
            3,
            json!({"id": "8001", "application_id": "111", "type": 3, "token": "t1",
            "guild_id": GUILD, "channel_id": THREAD, "member": member, "data": {"custom_id": "7:1"}}),
        ),
        dispatch(
            "INTERACTION_CREATE",
            4,
            json!({"id": "8002", "application_id": "111", "type": 2, "token": "t2",
            "guild_id": GUILD, "channel_id": THREAD, "member": member, "data": {"name": "status"}}),
        ),
        dispatch(
            "MESSAGE_CREATE",
            5,
            json!({"id": "9000", "channel_id": THREAD, "guild_id": GUILD,
            "author": {"id": "222"}, "content": "hi"}),
        ),
    ])
}

#[test]
fn taps_and_commands_are_answered_before_they_are_returned() {
    let wire = tap_and_command();
    let b = bot_with(FakeRest::default(), wire.clone());
    let polled = b.poll(8000, Some(ChatId(4000))).expect("polled");
    let kinds: Vec<&Kind> = polled.incoming.iter().map(|i| &i.kind).collect();
    assert!(
        matches!(
            kinds[0],
            Kind::Tap {
                card: CardId(7),
                choice: 1,
                ..
            }
        ),
        "{kinds:?}"
    );
    assert_eq!(
        kinds[1..],
        [&Kind::Text("/status".into()), &Kind::Text("hi".into())]
    );
    assert_eq!(polled.next, 9000);
    let got = calls(&b);
    assert_eq!(
        got[0],
        (
            "POST".into(),
            "/interactions/8001/t1/callback".into(),
            json!({"type": 6})
        )
    );
    assert_eq!(
        got[1],
        (
            "POST".into(),
            "/interactions/8002/t2/callback".into(),
            json!({"type": 4, "data": {"content": "`/status`", "allowed_mentions": {"parse": []}}})
        )
    );
    let identify: Value = serde_json::from_str(&wire.sent.lock().expect("sent")[0]).expect("JSON");
    assert_eq!(identify["op"], 2);
}

#[test]
fn the_paired_server_or_channel_gone_stops_remote() {
    let gone = |frame: Value| {
        let wire = FakeWire::playing(&[
            hello(),
            ready(&[GUILD]),
            dispatch(
                "GUILD_CREATE",
                2,
                json!({"id": GUILD, "channels": [{"id": CHANNEL, "type": 0}]}),
            ),
            frame,
        ]);
        bot_with(FakeRest::default(), wire)
            .poll(0, Some(ChatId(4000)))
            .err()
    };
    assert_eq!(
        gone(dispatch("GUILD_DELETE", 3, json!({"id": GUILD}))),
        Some(RemoteError::Kicked)
    );
    assert_eq!(
        gone(dispatch(
            "GUILD_DELETE",
            3,
            json!({"id": GUILD, "unavailable": true})
        )),
        None,
        "an outage"
    );
    assert_eq!(
        gone(dispatch(
            "CHANNEL_DELETE",
            3,
            json!({"id": CHANNEL, "type": 0})
        )),
        Some(RemoteError::ChannelGone)
    );
}

#[test]
fn a_fresh_session_after_the_first_catches_up() {
    let wire = FakeWire::playing(&[
        hello(),
        ready(&[GUILD]),
        dispatch(
            "GUILD_CREATE",
            2,
            json!({"id": GUILD, "channels": [{"id": CHANNEL, "type": 0}],
            "threads": [{"id": THREAD, "type": 11, "parent_id": CHANNEL}]}),
        ),
        json!({"close": 1000}),
        hello(),
        ready(&[GUILD]),
    ]);
    let message = json!([{"id": "9500", "channel_id": THREAD, "guild_id": GUILD, "author": {"id": "222"}, "content": "while away"}]);
    let rest = FakeRest::answering(&[
        ("GET", "/channels/4000/messages?after=9000", 200, json!([])),
        ("GET", "/channels/4001/messages?after=9000", 200, message),
    ]);
    let b = bot_with(rest, wire.clone());
    let polled = b.poll(9000, Some(ChatId(4000))).expect("polled");
    assert_eq!(
        polled.incoming.iter().map(|i| &i.kind).collect::<Vec<_>>(),
        [&Kind::Text("while away".into())]
    );
    assert_eq!(polled.next, 9500);
    let asked: Vec<String> = b.rest().calls().into_iter().map(|c| c.path).collect();
    assert_eq!(
        asked,
        [
            "/channels/4000/messages?after=9000&limit=100",
            "/channels/4001/messages?after=9000&limit=100"
        ]
    );
    assert_eq!(wire.opened.lock().expect("opened").len(), 2);
}

fn guild_with_thread() -> Value {
    dispatch(
        "GUILD_CREATE",
        2,
        json!({"id": GUILD, "channels": [{"id": CHANNEL, "type": 0}],
        "threads": [{"id": THREAD, "type": 11, "parent_id": CHANNEL}]}),
    )
}

#[test]
fn a_first_poll_starts_from_now_not_from_the_start() {
    let wire = FakeWire::playing(&[
        hello(),
        ready(&[GUILD]),
        guild_with_thread(),
        json!({"close": 1000}),
        hello(),
        ready(&[GUILD]),
    ]);
    let b = bot_with(FakeRest::default(), wire);
    let polled = b.poll(0, Some(ChatId(4000))).expect("polled");
    let asked: Vec<String> = b.rest().calls().into_iter().map(|c| c.path).collect();
    assert!(!asked.is_empty(), "the fresh session caught up");
    assert!(asked.iter().all(|p| !p.contains("after=0&")), "{asked:?}");
    let now_id = (fuxx_base::clock::now_unix() * 1000 - 1_420_070_400_000 - 60_000) << 22;
    assert!(
        polled.next >= i64::try_from(now_id).expect("fits"),
        "the cursor is this run's start"
    );
}

#[test]
fn an_error_keeps_what_the_poll_had_read() {
    let wire = FakeWire::playing(&[
        hello(),
        ready(&[GUILD]),
        guild_with_thread(),
        dispatch(
            "MESSAGE_CREATE",
            3,
            json!({"id": "9000", "channel_id": THREAD, "author": {"id": "222"}, "content": "hi"}),
        ),
        json!({"close": 1000}),
        hello(),
        ready(&[GUILD]),
    ]);
    let rest = FakeRest::answering(&[("GET", "/channels/4000/messages", 500, json!({}))]);
    let b = bot_with(rest, wire);
    assert_eq!(
        b.poll(9000, Some(ChatId(4000))).err(),
        Some(RemoteError::Offline)
    );
    let polled = b.poll(9000, Some(ChatId(4000))).expect("the next poll");
    assert_eq!(
        polled.incoming.iter().map(|i| &i.kind).collect::<Vec<_>>(),
        [&Kind::Text("hi".into())]
    );
    let tries = b
        .rest()
        .calls()
        .into_iter()
        .filter(|c| c.path.starts_with("/channels/4000/messages"))
        .count();
    assert_eq!(tries, 2, "the catch-up is tried again");
}

#[test]
fn an_invalid_session_waits_before_identifying() {
    let wire = FakeWire::playing(&[
        hello(),
        ready(&[GUILD]),
        json!({"op": 9, "d": false}),
        hello(),
    ]);
    let b = bot_with(FakeRest::default(), wire.clone());
    b.poll(0, Some(ChatId(4000))).expect("polled");
    b.poll(0, Some(ChatId(4000))).expect("polled");
    assert_eq!(
        wire.opened.lock().expect("opened").len(),
        1,
        "Discord asks for 1–5 s first"
    );
}

#[test]
fn quick_closes_back_off() {
    let wire = FakeWire::playing(&[
        json!({"close": null}),
        json!({"close": null}),
        json!({"close": null}),
    ]);
    let b = bot_with(FakeRest::default(), wire.clone());
    b.poll(0, Some(ChatId(4000))).expect("polled");
    assert_eq!(
        wire.opened.lock().expect("opened").len(),
        2,
        "once at once, then a pause"
    );
}

#[test]
fn what_a_replaced_link_read_comes_back() {
    let b = bot_with(FakeRest::default(), FakeWire::playing(&[hello()]));
    let fly = crate::Incoming {
        chat: ChatId(4000),
        user: UserId(222),
        thread: None,
        date: 0,
        threads_on: true,
        kind: Kind::Text("FLY-0001".into()),
    };
    b.unread(vec![fly.clone()]);
    assert_eq!(b.poll(0, None).expect("polled").incoming, [fly]);
}

#[test]
fn editing_a_card_in_an_archived_thread_reopens_it() {
    let b = bot(FakeRest::answering(&[(
        "PATCH",
        "/channels/4001/messages/77",
        400,
        json!({"code": 50083}),
    )]));
    let edit = Out::EditCard {
        card: CardId(3),
        text: "Allowed".into(),
        buttons: Vec::new(),
    };
    assert!(matches!(run(&b, &edit), Ok(Done::Nothing)));
    let paths: Vec<(String, String)> = calls(&b).into_iter().map(|(m, p, _)| (m, p)).collect();
    assert_eq!(
        paths,
        [
            ("PATCH".into(), "/channels/4001/messages/77".into()),
            ("PATCH".into(), "/channels/4001".into()),
            ("PUT".into(), "/channels/4001/thread-members/222".into()),
            ("PATCH".into(), "/channels/4001/messages/77".into()),
        ]
    );
}

#[test]
fn a_long_list_keeps_its_last_row() {
    let b = bot(FakeRest::default());
    let mut many: Vec<Vec<Button>> = taps(30).into_iter().map(|b| vec![b]).collect();
    many.push(vec![Button::Tap {
        label: "Done".into(),
        card: CardId(3),
        choice: 255,
    }]);
    run(&b, &post(Place::Main, "Pick some", many)).expect("posted");
    let rows = calls(&b)[0].2["components"].clone();
    let labels: Vec<String> = rows
        .as_array()
        .expect("rows")
        .iter()
        .flat_map(|r| r["components"].as_array().expect("buttons").clone())
        .map(|b| b["label"].as_str().expect("label").to_string())
        .collect();
    assert_eq!(labels.len(), 25);
    assert_eq!(labels[0], "Option 0");
    assert_eq!(
        labels.last().map(String::as_str),
        Some("Done"),
        "a multi-pick's Done stays"
    );
}
