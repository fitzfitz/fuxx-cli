//! The core: topics per tab, their lifecycle, and what an incoming message or tap means.

use super::*;
use crate::{
    Button, ChatId, Incoming, Kind, Look, Out, Pairing, Place, TabView, ThreadId, ToTab, UserId,
};
use fuxx_base::ids::TabId;

const CHAT: ChatId = ChatId(-1_001_234_567_890);
const YOU: UserId = UserId(42);
const NOW: u64 = 2_000_000;
const TAB: TabId = TabId(1);
const TOPIC: ThreadId = ThreadId(7);

struct NoLook;
impl Look for NoLook {
    fn view(&self, _tab: TabId) -> Option<TabView> {
        None
    }
}

fn remote() -> Remote {
    Remote::new(
        Pairing {
            chat: CHAT,
            user: YOU,
            app: crate::ChatKind::Telegram,
        },
        1,
    )
}

/// A remote with `TAB` on and its topic made.
fn flying() -> Remote {
    let mut r = remote();
    r.tab_on(TAB, "api-refactor", "claude");
    r.thread_made(TAB, TOPIC);
    r
}

fn from_you(thread: Option<ThreadId>, kind: Kind) -> Incoming {
    Incoming {
        chat: CHAT,
        user: YOU,
        thread,
        date: NOW,
        threads_on: true,
        kind,
    }
}

fn text(thread: Option<ThreadId>, words: &str) -> Incoming {
    from_you(thread, Kind::Text(words.into()))
}

/// A post as the phone shows it.
fn post_text(out: &Out) -> String {
    match out {
        Out::Post { text, .. } => crate::telegram::html::plain_text(text, usize::MAX),
        other => panic!("not a post: {other:?}"),
    }
}

#[test]
fn tab_on_makes_a_topic_named_after_the_tab() {
    let mut r = remote();
    assert_eq!(
        r.tab_on(TAB, "api-refactor", "claude"),
        vec![Out::MakeThread {
            tab: TAB,
            name: "✈ api-refactor · claude".into()
        }]
    );
    assert_eq!(r.remote_tabs(), vec![TAB]);
}

#[test]
fn topic_names_are_capped_at_128_chars() {
    let name = thread_name(&"x".repeat(300), "claude", 128);
    assert_eq!(name.chars().count(), 128);
    assert!(name.ends_with('…'));
}

#[test]
fn off_then_on_reopens_the_same_topic() {
    let mut r = flying();
    let off = r.tab_off(TAB);
    assert_eq!(off.len(), 2);
    assert_eq!(post_text(&off[0]), "✈ landed: remote off");
    assert_eq!(off[1], Out::CloseThread { thread: TOPIC });
    assert!(r.remote_tabs().is_empty());
    assert_eq!(
        r.tab_on(TAB, "api-refactor", "claude"),
        vec![Out::ReopenThread { thread: TOPIC }]
    );
}

#[test]
fn closing_a_tab_posts_and_closes() {
    let mut r = flying();
    let out = r.tab_closed(TAB);
    assert_eq!(post_text(&out[0]), "✕ tab closed");
    assert_eq!(out[1], Out::CloseThread { thread: TOPIC });
    assert!(r.remote_tabs().is_empty());
    assert!(r.open_threads().is_empty());
}

#[test]
fn quit_closes_every_open_topic() {
    let mut r = flying();
    r.tab_on(TabId(2), "docs", "codex");
    r.thread_made(TabId(2), ThreadId(8));
    let out = r.quit();
    assert_eq!(
        out.iter()
            .filter(|o| matches!(o, Out::CloseThread { .. }))
            .count(),
        2
    );
    assert!(
        out.iter()
            .filter(|o| matches!(o, Out::Post { .. }))
            .all(|o| post_text(o) == "fuxx quit: remote off")
    );
    assert!(r.open_threads().is_empty());
}

#[test]
fn rename_renames_the_topic() {
    let mut r = flying();
    assert_eq!(
        r.tab_renamed(TAB, "flaky tests", "claude"),
        vec![Out::RenameThread {
            thread: TOPIC,
            name: "✈ flaky tests · claude".into()
        }]
    );
}

#[test]
fn a_rename_before_the_topic_exists_is_applied_when_it_does() {
    let mut r = remote();
    r.tab_on(TAB, "api-refactor", "claude");
    assert!(r.tab_renamed(TAB, "flaky tests", "claude").is_empty());
    assert_eq!(
        r.thread_made(TAB, TOPIC),
        vec![Out::RenameThread {
            thread: TOPIC,
            name: "✈ flaky tests · claude".into()
        }]
    );
}

#[test]
fn landing_before_the_topic_exists_closes_it_when_it_does() {
    let mut r = remote();
    r.tab_on(TAB, "api-refactor", "claude");
    assert!(r.tab_off(TAB).is_empty());
    assert_eq!(
        r.thread_made(TAB, TOPIC),
        vec![Out::CloseThread { thread: TOPIC }]
    );
}

#[test]
fn strangers_and_other_chats_are_ignored() {
    let mut r = flying();
    let mut stranger = text(Some(TOPIC), "rm -rf");
    stranger.user = UserId(99);
    assert_eq!(r.incoming(stranger, NOW, false, &NoLook), Step::default());
    let mut elsewhere = text(Some(TOPIC), "hi");
    elsewhere.chat = ChatId(-1_009);
    assert_eq!(r.incoming(elsewhere, NOW, false, &NoLook), Step::default());
}

#[test]
fn text_in_a_topic_goes_to_its_tab() {
    let mut r = flying();
    let step = r.incoming(text(Some(TOPIC), "fix the tests"), NOW, false, &NoLook);
    assert!(step.out.is_empty());
    assert_eq!(
        step.to_tab,
        vec![ToTab::Send {
            tab: TAB,
            text: "fix the tests".into()
        }]
    );
}

#[test]
fn text_in_a_landed_topic_is_refused() {
    let mut r = flying();
    r.tab_off(TAB);
    let step = r.incoming(text(Some(TOPIC), "hello?"), NOW, false, &NoLook);
    assert!(step.to_tab.is_empty());
    assert!(post_text(&step.out[0]).contains("isn't remote"));
}

#[test]
fn a_message_over_ten_minutes_late_is_dropped_with_a_reply() {
    let mut r = flying();
    let mut late = text(Some(TOPIC), "fix the tests");
    late.date = NOW - LATE_AFTER - 1;
    let step = r.incoming(late, NOW, false, &NoLook);
    assert!(step.to_tab.is_empty());
    assert!(post_text(&step.out[0]).contains("10 minutes late"));
    let mut on_time = text(Some(TOPIC), "fix the tests");
    on_time.date = NOW - LATE_AFTER;
    assert_eq!(r.incoming(on_time, NOW, false, &NoLook).to_tab.len(), 1);
}

#[test]
fn taps_after_a_poll_gap_are_dropped() {
    let mut r = flying();
    let tap = from_you(
        Some(TOPIC),
        Kind::Tap {
            tap: "t1".into(),
            card: crate::CardId(1),
            choice: 0,
        },
    );
    let step = r.incoming(tap, NOW, true, &NoLook);
    assert!(step.to_tab.is_empty());
    match &step.out[..] {
        [
            Out::Ack {
                tap,
                text: Some(text),
            },
        ] => {
            assert_eq!(tap, "t1");
            assert!(text.contains("while the Mac was away"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn land_turns_remote_off() {
    let mut r = flying();
    let step = r.incoming(text(Some(TOPIC), "/land"), NOW, false, &NoLook);
    assert_eq!(step.to_tab, vec![ToTab::Land { tab: TAB }]);
    assert_eq!(post_text(&step.out[0]), "✈ landed: remote off");
    assert_eq!(step.out[1], Out::CloseThread { thread: TOPIC });
    assert!(r.remote_tabs().is_empty());
}

#[test]
fn other_slash_words_get_do_this_at_the_mac() {
    let mut r = flying();
    let step = r.incoming(text(Some(TOPIC), "/new"), NOW, false, &NoLook);
    assert!(step.to_tab.is_empty());
    assert_eq!(post_text(&step.out[0]), "Do this at the Mac.");
}

#[test]
fn list_in_general_links_each_tab() {
    let mut r = flying();
    let step = r.incoming(text(None, "/list"), NOW, false, &NoLook);
    match &step.out[..] {
        [
            Out::Post {
                to: Place::Main,
                buttons,
                ..
            },
        ] => assert_eq!(
            buttons,
            &vec![vec![Button::Link {
                label: "✈ api-refactor · claude".into(),
                url: "https://t.me/c/1234567890/7".into(),
            }]]
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn someone_joining_lands_every_tab() {
    let mut r = flying();
    let mut joined = from_you(None, Kind::Joined);
    joined.user = UserId(99);
    let step = r.incoming(joined, NOW, false, &NoLook);
    assert_eq!(
        post_text(&step.out[0]),
        "✈ landed: someone joined this group"
    );
    assert_eq!(step.out[1], Out::CloseThread { thread: TOPIC });
    assert_eq!(step.to_tab, vec![ToTab::Land { tab: TAB }]);
    assert!(r.remote_tabs().is_empty());
}

#[test]
fn trouble_lands_every_tab_without_posting() {
    let mut r = flying();
    assert!(r.trouble().is_empty());
    assert!(r.remote_tabs().is_empty());
}

#[test]
fn photos_and_stickers_get_a_text_only_reply() {
    let mut r = flying();
    let step = r.incoming(from_you(Some(TOPIC), Kind::NotText), NOW, false, &NoLook);
    assert!(step.to_tab.is_empty());
    assert_eq!(
        post_text(&step.out[0]),
        "Only text for now — send it as a message."
    );
}

#[test]
fn edits_are_not_sent() {
    let mut r = flying();
    let step = r.incoming(from_you(Some(TOPIC), Kind::Edited), NOW, false, &NoLook);
    assert!(step.to_tab.is_empty());
    assert_eq!(
        post_text(&step.out[0]),
        "Edits aren't sent to the agent — send it again."
    );
}

#[test]
fn added_elsewhere_is_left_silently() {
    let mut r = flying();
    let mut added = from_you(None, Kind::AddedElsewhere);
    added.chat = ChatId(-1_009);
    let step = r.incoming(added, NOW, false, &NoLook);
    assert_eq!(
        step.out,
        vec![Out::Leave {
            chat: ChatId(-1_009)
        }]
    );
    assert!(step.to_tab.is_empty());
}

#[test]
fn clear_in_general_gets_the_same_reply_as_status() {
    let mut r = flying();
    let status = r.incoming(text(None, "/status"), NOW, false, &NoLook);
    let clear = r.incoming(text(None, "/clear"), NOW, false, &NoLook);
    assert!(clear.to_tab.is_empty());
    assert_eq!(post_text(&clear.out[0]), post_text(&status.out[0]));
}

#[test]
fn thread_names_fit_the_app() {
    let title = "t".repeat(200);
    for (app, max) in [
        (crate::ChatKind::Discord, 100),
        (crate::ChatKind::Telegram, 128),
    ] {
        let mut r = crate::fixture::flying_on(app);
        let made = r.tab_on(TabId(5), &title, "claude");
        let name = made
            .iter()
            .find_map(|o| match o {
                Out::MakeThread { name, .. } => Some(name.clone()),
                _ => None,
            })
            .expect("a thread made");
        assert!(
            name.chars().count() <= max,
            "{app:?}: {}",
            name.chars().count()
        );
        assert!(name.starts_with("✈ "), "{name}");
    }
}

#[test]
fn discord_hears_its_own_words() {
    let texts = |outs: &[Out]| -> Vec<String> {
        outs.iter()
            .filter_map(|o| match o {
                Out::Post { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    let mut r = crate::fixture::flying_on(crate::ChatKind::Discord);
    let main = r.incoming(text(None, "hello"), NOW, false, &NoLook);
    assert!(
        texts(&main.out)
            .iter()
            .any(|t| t.contains("Here in the channel")),
        "{:?}",
        main.out
    );
    let landed = texts(&r.someone_joined());
    assert!(
        landed
            .iter()
            .all(|t| t.contains("this server") && !t.contains("group")),
        "{landed:?}"
    );
}
