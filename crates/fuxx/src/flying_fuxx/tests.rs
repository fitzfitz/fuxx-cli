//! The remote host's pure parts: its two files, pairing's steps, the poller's back-off and gap, which failures stop
//! it, Telegram's clock, and the sender's queue.

use super::files::{forget_pairing, load_pairing, load_topics, save_pairing, save_topics};
use super::host::{PairingState, fresh, stops_remote, telegram_now, trouble};
use super::link::{backoff, coalesce, fatal, fatal_in, is_gap, retries, retry_wait};
use super::pairing::{PairStep, pair_step, refused};
use fuxx_base::ids::TabId;
use fuxx_remote::{
    ChatId, ChatKind, Incoming, Kind, Look, Out, PairCode, Pairing, Place, Remote, RemoteError,
    TabView, ThreadId, UserId,
};
use std::time::Duration;

const CHAT: ChatId = ChatId(-1_001_234_567_890);

fn dir(name: &str) -> std::path::PathBuf {
    let dir = fuxx_base::test_temp::dir(name);
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

fn says(text: &str, forum: bool) -> Incoming {
    Incoming {
        chat: CHAT,
        user: UserId(42),
        thread: None,
        date: 1_000,
        threads_on: forum,
        kind: Kind::Text(text.into()),
    }
}

#[test]
fn pairing_file_round_trips() {
    let dir = dir("flying-pairing");
    assert_eq!(load_pairing(&dir), None);
    let pairing = Pairing {
        chat: CHAT,
        user: UserId(42),
        app: fuxx_remote::ChatKind::Telegram,
    };
    save_pairing(&dir, &pairing, "fuxx remote").expect("saved");
    assert_eq!(
        load_pairing(&dir),
        Some((pairing, "fuxx remote".to_string()))
    );
    let text = std::fs::read_to_string(dir.join("flying-fuxx.json")).expect("the file");
    assert!(text.contains("\"app\":\"telegram\""), "{text}");
    forget_pairing(&dir);
    assert_eq!(load_pairing(&dir), None);
}

#[test]
fn topics_file_round_trips() {
    let dir = dir("flying-topics");
    save_topics(&dir, CHAT, &[ThreadId(7), ThreadId(9)]).expect("saved");
    assert_eq!(
        load_topics(&dir),
        Some((CHAT, vec![ThreadId(7), ThreadId(9)]))
    );
}

#[test]
fn a_missing_or_bad_topics_file_is_empty() {
    let dir = dir("flying-topics-bad");
    assert_eq!(load_topics(&dir), None);
    std::fs::write(dir.join("flying-topics.json"), "{not json").expect("written");
    assert_eq!(load_topics(&dir), None);
}

#[test]
fn pairing_accepts_only_a_live_code() {
    let code = PairCode::new([0, 7], 1_000);
    assert_eq!(
        pair_step(&code, &says("FLY-0008", true), 1_001),
        PairStep::Ignore
    );
    assert_eq!(
        pair_step(&code, &says("FLY-0007", true), 1_000 + 600),
        PairStep::Ignore
    );
    assert_eq!(
        pair_step(&code, &says("FLY-0007", true), 1_001),
        PairStep::Check(Pairing {
            chat: CHAT,
            user: UserId(42),
            app: fuxx_remote::ChatKind::Telegram,
        })
    );
}

#[test]
fn a_group_without_topics_is_refused_with_why() {
    let code = PairCode::new([0, 7], 1_000);
    match pair_step(&code, &says("FLY-0007", false), 1_001) {
        PairStep::Refused(e) => assert_eq!(e, RemoteError::ThreadsOff),
        other => panic!("{other:?}"),
    }
}

fn problem(state: PairingState) -> String {
    match state {
        PairingState::Pairing {
            problem: Some(p), ..
        } => p,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_bot_that_isnt_admin_is_refused_with_why() {
    let code = PairCode::new([0, 7], 1_000);
    assert!(
        problem(refused(
            "my_bot",
            code,
            &RemoteError::NotAdmin,
            ChatKind::Telegram
        ))
        .contains("admin with Manage topics")
    );
}

#[test]
fn a_group_with_others_is_refused_with_why() {
    let code = PairCode::new([0, 7], 1_000);
    assert!(
        problem(refused(
            "my_bot",
            code,
            &RemoteError::NotAlone,
            ChatKind::Telegram
        ))
        .contains("only you and the bot")
    );
}

#[test]
fn backoff_doubles_to_sixty() {
    let secs: Vec<u64> = (1..=9).map(|n| backoff(n).as_secs()).collect();
    assert_eq!(secs, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
    assert_eq!(backoff(0), Duration::from_secs(1));
}

#[test]
fn a_poll_gap_over_two_minutes_is_a_gap() {
    assert!(!is_gap(1_000, 1_120));
    assert!(is_gap(1_000, 1_121));
}

fn why(state: PairingState) -> String {
    match state {
        PairingState::Trouble { why, .. } => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_revoked_token_stops_polling_and_says_why() {
    assert!(fatal(&RemoteError::TokenRevoked));
    assert!(
        why(trouble(
            "my_bot",
            &RemoteError::TokenRevoked,
            ChatKind::Telegram
        ))
        .contains("Paste a new one")
    );
}

#[test]
fn a_conflict_stops_polling_and_says_why() {
    assert!(fatal(&RemoteError::Conflict));
    assert_eq!(
        why(trouble(
            "my_bot",
            &RemoteError::Conflict,
            ChatKind::Telegram
        )),
        "Another program is reading this bot's messages (fuxx on another Mac?). Stop it, then Pair again."
    );
}

#[test]
fn a_kicked_or_moved_bot_stops_polling_and_says_why() {
    assert!(fatal(&RemoteError::Kicked) && fatal(&RemoteError::Moved(ChatId(-1009))));
    assert!(
        why(trouble(
            "my_bot",
            &RemoteError::Moved(ChatId(-1009)),
            ChatKind::Telegram
        ))
        .contains("Pair again")
    );
    assert!(
        !fatal(&RemoteError::Offline)
            && !fatal(&RemoteError::ThreadClosed)
            && !fatal(&RemoteError::TooFast { wait: 3 })
    );
}

struct NoLook;
impl Look for NoLook {
    fn view(&self, _tab: TabId) -> Option<TabView> {
        None
    }
}

#[test]
fn the_clock_offset_moves_now() {
    let server_now = 2_000_000;
    // The Mac runs 15 minutes fast: Telegram's clock says the message is fresh.
    let local = server_now + 900;
    assert_eq!(telegram_now(local, -900), server_now);
    let mut remote = Remote::new(
        Pairing {
            chat: CHAT,
            user: UserId(42),
            app: fuxx_remote::ChatKind::Telegram,
        },
        1,
    );
    remote.tab_on(TabId(1), "api-refactor", "claude");
    remote.thread_made(TabId(1), ThreadId(7));
    let mut msg = says("fix the tests", true);
    msg.thread = Some(ThreadId(7));
    msg.date = server_now;
    let step = remote.incoming(msg, telegram_now(local, -900), false, &NoLook);
    assert_eq!(step.to_tab.len(), 1);
}

#[test]
fn queued_renames_of_one_topic_keep_the_last() {
    let rename = |thread: i64, name: &str| {
        (
            CHAT,
            Out::RenameThread {
                thread: ThreadId(thread),
                name: name.into(),
            },
        )
    };
    let post = (
        CHAT,
        Out::Post {
            to: Place::Main,
            text: "hi".into(),
            file: None,
            buttons: Vec::new(),
            card: None,
        },
    );
    let batch = vec![
        rename(7, "a"),
        post.clone(),
        rename(8, "x"),
        rename(7, "b"),
        rename(7, "c"),
    ];
    assert_eq!(coalesce(batch), vec![post, rename(8, "x"), rename(7, "c")]);
}

fn topic_post(thread: i64) -> (ChatId, Out) {
    (
        CHAT,
        Out::Post {
            to: Place::Thread(ThreadId(thread)),
            text: "done".into(),
            file: None,
            buttons: Vec::new(),
            card: None,
        },
    )
}

fn typing(thread: i64) -> (ChatId, Out) {
    (
        CHAT,
        Out::Typing {
            thread: ThreadId(thread),
        },
    )
}

#[test]
fn typing_dropped_when_its_topic_has_a_post_in_the_batch() {
    assert_eq!(
        coalesce(vec![typing(7), topic_post(7)]),
        vec![topic_post(7)]
    );
    assert_eq!(
        coalesce(vec![typing(7), topic_post(8)]),
        vec![typing(7), topic_post(8)]
    );
}

#[test]
fn typing_is_never_retried() {
    assert!(!retries(&typing(7).1));
    assert!(retries(&topic_post(7).1));
}

#[test]
fn a_failure_in_another_chat_is_never_fatal() {
    let elsewhere = ChatId(-1009);
    assert!(!fatal_in(&RemoteError::Kicked, elsewhere, Some(CHAT)));
    assert!(!fatal_in(&RemoteError::Kicked, CHAT, None));
    assert!(fatal_in(&RemoteError::Kicked, CHAT, Some(CHAT)));
    // A bot that lost its admin rights in the paired group stops remote (edge case 4).
    assert!(fatal_in(&RemoteError::NotAdmin, CHAT, Some(CHAT)));
    assert!(!fatal_in(&RemoteError::Offline, CHAT, Some(CHAT)));
}

#[test]
fn a_stale_links_event_is_ignored() {
    assert!(fresh(3, 3));
    assert!(!fresh(2, 3));
}

#[test]
fn someone_joining_the_paired_group_stops_remote() {
    let mut joined = says("", true);
    joined.kind = Kind::Joined;
    assert_eq!(stops_remote(&joined, CHAT), Some(RemoteError::NotAlone));
    joined.chat = ChatId(-1009);
    assert_eq!(stops_remote(&joined, CHAT), None);
    assert_eq!(stops_remote(&says("hi", true), CHAT), None);
}

#[test]
fn offline_posts_are_retried() {
    assert_eq!(
        retry_wait(&RemoteError::Offline, 3),
        Some(Duration::from_secs(4))
    );
    assert_eq!(
        retry_wait(&RemoteError::TooFast { wait: 7 }, 1),
        Some(Duration::from_secs(7))
    );
    assert_eq!(retry_wait(&RemoteError::ThreadClosed, 1), None);
    assert_eq!(
        retry_wait(
            &RemoteError::Api {
                code: 400,
                about: "x".into()
            },
            1
        ),
        None
    );
}

#[test]
fn pair_hint_says_where_to_send_the_code() {
    assert_eq!(
        super::page::pair_hint("FLY-0421", ChatKind::Telegram),
        "In Telegram, send FLY-0421 as a message in your group's General topic. The code works for 10 minutes."
    );
}

#[test]
fn guide_says_where_the_code_goes_and_how_to_see_the_commands() {
    let guide = super::guide::GUIDE;
    assert!(guide.contains("General topic"));
    assert!(guide.contains("send that code as a message"));
    assert!(guide.contains("type / to see the commands"));
}

#[test]
fn the_apps_own_posts_are_shown_as_written() {
    let words = "Type /flying-fuxx in a *tab*.";
    match super::host::post(words) {
        Out::Post { text, .. } => assert_eq!(text, fuxx_remote::plain(words)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_batch_keeps_one_typing_sign_per_topic_the_last() {
    let post9 = topic_post(9);
    assert_eq!(
        coalesce(vec![
            typing(7),
            typing(8),
            typing(7),
            post9.clone(),
            typing(7),
            typing(8)
        ]),
        vec![post9, typing(7), typing(8)]
    );
}

#[test]
fn discords_stopping_errors_are_fatal() {
    for e in [
        RemoteError::IntentsOff,
        RemoteError::ChannelGone,
        RemoteError::MissingPermission("Send Messages".into()),
    ] {
        assert!(fatal(&e), "{e:?}");
        assert!(fatal_in(&e, CHAT, Some(CHAT)), "{e:?}");
        assert!(!fatal_in(&e, ChatId(-1), Some(CHAT)), "{e:?}");
    }
    assert!(!fatal(&RemoteError::NotTextChannel) && !fatal(&RemoteError::OtherServers(Vec::new())));
    for code in 4010..=4013 {
        let gateway = RemoteError::Api {
            code,
            about: "closed".into(),
        };
        assert!(
            fatal(&gateway),
            "Discord's Gateway refused for good ({code}): retrying burns identifies"
        );
    }
    assert!(!fatal(&RemoteError::Api {
        code: 400,
        about: "bad".into()
    }));
}

#[test]
fn the_app_choice_is_kept() {
    let dir = dir("flying-app");
    let _ = std::fs::remove_file(dir.join("flying-app.json"));
    assert_eq!(
        super::files::load_app(&dir),
        ChatKind::Telegram,
        "Telegram until you choose"
    );
    super::files::save_app(&dir, ChatKind::Discord).expect("saved");
    assert_eq!(super::files::load_app(&dir), ChatKind::Discord);
    let pairing = Pairing {
        chat: ChatId(4000),
        user: UserId(42),
        app: ChatKind::Discord,
    };
    save_pairing(&dir, &pairing, "fuxx").expect("saved");
    assert_eq!(
        load_pairing(&dir),
        Some((pairing, "fuxx".to_string())),
        "a pairing keeps its app"
    );
}

#[test]
fn choosing_the_other_app_while_paired_asks_first() {
    use super::app_choice::{AppChoice, app_choice};
    let paired = PairingState::Paired {
        bot: "my_bot".into(),
        group: "fuxx remote".into(),
    };
    assert_eq!(
        app_choice(&paired, ChatKind::Telegram, ChatKind::Discord, false),
        AppChoice::Ask("Unpair from fuxx remote to use Discord?".into())
    );
    assert_eq!(
        app_choice(&paired, ChatKind::Telegram, ChatKind::Telegram, false),
        AppChoice::Same
    );
    let unpaired = PairingState::Unpaired {
        bot: "my_bot".into(),
    };
    assert_eq!(
        app_choice(&unpaired, ChatKind::Telegram, ChatKind::Discord, false),
        AppChoice::Switch
    );
    assert_eq!(
        app_choice(&unpaired, ChatKind::Telegram, ChatKind::Discord, true),
        AppChoice::Wait,
        "a token check or pairing is running for this app"
    );
}

#[test]
fn discord_refusals_read_in_discord_words() {
    let code = PairCode::new([0, 7], 1_000);
    let state = refused(
        "my_bot",
        code,
        &RemoteError::OtherServers(vec!["Gaming".into()]),
        ChatKind::Discord,
    );
    let PairingState::Pairing {
        problem: Some(why), ..
    } = state
    else {
        panic!("a refusal");
    };
    assert!(why.contains("Gaming") && !why.contains("group"), "{why}");
    let hint = super::page::pair_hint("FLY-0421", ChatKind::Discord);
    assert!(
        hint.starts_with("In Discord, send FLY-0421") && !hint.contains("topic"),
        "{hint}"
    );
    let guide = super::guide::GUIDE_DISCORD;
    for step in [
        "Message Content Intent",
        "Server Members Intent",
        "Public Bot off",
        "All messages",
        "Manage Threads",
    ] {
        assert!(guide.contains(step), "{step}");
    }
}

#[test]
fn a_server_added_while_fuxx_was_off_is_left_not_refused() {
    use super::host::stops_at_launch;
    assert!(
        !stops_at_launch(&RemoteError::OtherServers(vec!["Gaming".into()])),
        "the Gateway lists it and the core leaves it"
    );
    assert!(!stops_at_launch(&RemoteError::Offline));
    assert!(stops_at_launch(&RemoteError::NotAlone));
    assert!(stops_at_launch(&RemoteError::Kicked));
}
