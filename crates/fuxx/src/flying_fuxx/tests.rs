//! The remote host's pure parts: its two files, pairing's steps, the poller's back-off and gap, which failures stop
//! it, Telegram's clock, and the sender's queue.

use super::files::{forget_pairing, load_pairing, load_topics, save_pairing, save_topics};
use super::host::{PairStep, PairingState, pair_step, refused, telegram_now, trouble};
use super::link::{backoff, coalesce, fatal, is_gap};
use fuxx_base::ids::TabId;
use fuxx_remote::{
    ChatId, Incoming, Kind, Look, Out, PairCode, Pairing, Place, Remote, RemoteError, TabView,
    TopicId, UserId,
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
        topic: None,
        date: 1_000,
        chat_is_forum: forum,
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
    save_topics(&dir, CHAT, &[TopicId(7), TopicId(9)]).expect("saved");
    assert_eq!(
        load_topics(&dir),
        Some((CHAT, vec![TopicId(7), TopicId(9)]))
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
            user: UserId(42)
        })
    );
}

#[test]
fn a_group_without_topics_is_refused_with_why() {
    let code = PairCode::new([0, 7], 1_000);
    match pair_step(&code, &says("FLY-0007", false), 1_001) {
        PairStep::Refused(why) => assert!(why.contains("Topics"), "{why}"),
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
        problem(refused("my_bot", code, &RemoteError::NotAdmin))
            .contains("admin with Manage topics")
    );
}

#[test]
fn a_group_with_others_is_refused_with_why() {
    let code = PairCode::new([0, 7], 1_000);
    assert!(
        problem(refused("my_bot", code, &RemoteError::NotAlone)).contains("only you and the bot")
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
    assert!(why(trouble("my_bot", &RemoteError::TokenRevoked)).contains("Paste a new one"));
}

#[test]
fn a_conflict_stops_polling_and_says_why() {
    assert!(fatal(&RemoteError::Conflict));
    assert_eq!(
        why(trouble("my_bot", &RemoteError::Conflict)),
        "Another program is reading this bot's messages (fuxx on another Mac?). Stop it, then Pair again."
    );
}

#[test]
fn a_kicked_or_moved_bot_stops_polling_and_says_why() {
    assert!(fatal(&RemoteError::Kicked) && fatal(&RemoteError::Moved(ChatId(-1009))));
    assert!(why(trouble("my_bot", &RemoteError::Moved(ChatId(-1009)))).contains("Pair again"));
    assert!(
        !fatal(&RemoteError::Offline)
            && !fatal(&RemoteError::TopicClosed)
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
    let mut remote = Remote::new(Pairing {
        chat: CHAT,
        user: UserId(42),
    });
    remote.tab_on(TabId(1), "api-refactor", "claude");
    remote.topic_made(TabId(1), TopicId(7));
    let mut msg = says("fix the tests", true);
    msg.topic = Some(TopicId(7));
    msg.date = server_now;
    let step = remote.incoming(msg, telegram_now(local, -900), false, &NoLook);
    assert_eq!(step.to_tab.len(), 1);
}

#[test]
fn queued_renames_of_one_topic_keep_the_last() {
    let rename = |topic: i32, name: &str| {
        (
            CHAT,
            Out::RenameTopic {
                topic: TopicId(topic),
                name: name.into(),
            },
        )
    };
    let post = (
        CHAT,
        Out::Post {
            to: Place::General,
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
