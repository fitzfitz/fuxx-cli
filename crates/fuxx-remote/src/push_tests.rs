//! What is sent by itself: final outputs, errors, the new-conversation line; and what happens when a post can't go.

use super::*;
use crate::fixture::{TAB, TOPIC, flying, flying_on, posts, view};
use crate::{ChatKind, Limits};
use crate::{Out, Pairing, Place, Remote, ThreadId, TurnEnd};
use fuxx_base::ids::TabId;

fn ended(text: &str) -> TurnEnd {
    TurnEnd {
        text: Some(text.into()),
        error: None,
        at: None,
    }
}

#[test]
fn final_output_is_posted_in_the_topic() {
    let mut r = flying();
    assert_eq!(
        r.turn_ended(TAB, ended("All green.")),
        vec![Out::Post {
            to: Place::Thread(TOPIC),
            text: "All green.".into(),
            file: None,
            buttons: Vec::new(),
            card: None,
        }]
    );
}

#[test]
fn long_final_output_goes_as_a_file() {
    let mut r = flying();
    let long_output = Limits::of(ChatKind::Telegram).long_output;
    let long = "a".repeat(long_output + 1);
    match &r.turn_ended(TAB, ended(&long))[..] {
        [
            Out::Post {
                text,
                file: Some((name, body)),
                ..
            },
        ] => {
            assert_eq!(name, "output.md");
            assert_eq!(body, &long);
            assert_eq!(text, &format!("{}…", "a".repeat(CAPTION)));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!((long_output, CAPTION), (3500, 300));
    // At the threshold it is still a plain post.
    assert!(matches!(
        &r.turn_ended(TAB, ended(&"a".repeat(long_output)))[..],
        [Out::Post { file: None, .. }]
    ));
}

#[test]
fn a_turn_with_no_words_posts_nothing() {
    let mut r = flying();
    assert!(r.turn_ended(TAB, TurnEnd::default()).is_empty());
}

#[test]
fn an_error_turn_says_so() {
    let mut r = flying();
    let out = r.turn_ended(
        TAB,
        TurnEnd {
            text: None,
            error: Some("exit code 1".into()),
            at: None,
        },
    );
    assert_eq!(
        posts(&out),
        vec!["⚠ The turn ended with an error: exit code 1"]
    );
}

#[test]
fn a_landed_tab_gets_no_pushes() {
    let mut r = flying();
    r.tab_off(TAB);
    assert!(r.turn_ended(TAB, ended("All green.")).is_empty());
    assert!(r.observe(TAB, &view()).is_empty());
}

#[test]
fn posts_wait_for_the_topic() {
    let mut r = Remote::new(
        Pairing {
            chat: crate::fixture::CHAT,
            user: crate::fixture::YOU,
            app: crate::ChatKind::Telegram,
        },
        1,
    );
    r.tab_on(TAB, "api-refactor", "claude");
    assert!(r.turn_ended(TAB, ended("All green.")).is_empty());
    assert_eq!(posts(&r.thread_made(TAB, TOPIC)), vec!["All green."]);
}

#[test]
fn a_tab_closed_before_its_topic_exists() {
    let mut r = Remote::new(
        Pairing {
            chat: crate::fixture::CHAT,
            user: crate::fixture::YOU,
            app: crate::ChatKind::Telegram,
        },
        1,
    );
    r.tab_on(TAB, "api-refactor", "claude");
    r.turn_ended(TAB, ended("All green."));
    assert!(r.tab_closed(TAB).is_empty());
    assert_eq!(
        r.thread_made(TAB, TOPIC),
        vec![Out::CloseThread { thread: TOPIC }]
    );
}

#[test]
fn a_new_conversation_is_marked_in_the_topic() {
    let mut r = flying();
    assert!(r.observe(TAB, &view()).is_empty());
    assert!(r.observe(TAB, &view()).is_empty());
    let mut cleared = view();
    cleared.conversation = "c2".into();
    assert_eq!(
        posts(&r.observe(TAB, &cleared)),
        vec!["— new conversation —"]
    );
}

#[test]
fn a_closed_topic_is_reopened_and_the_post_sent_again() {
    let mut r = flying();
    let post = r.turn_ended(TAB, ended("All green.")).remove(0);
    assert_eq!(
        r.post_failed(post.clone(), ThreadState::Closed),
        vec![Out::ReopenThread { thread: TOPIC }, post]
    );
}

#[test]
fn a_deleted_topic_is_made_again_and_the_post_sent_again() {
    let mut r = flying();
    let post = r.turn_ended(TAB, ended("All green.")).remove(0);
    assert_eq!(
        r.post_failed(post, ThreadState::Gone),
        vec![Out::MakeThread {
            tab: TAB,
            name: "✈ api-refactor · claude".into()
        }]
    );
    assert_eq!(posts(&r.thread_made(TAB, ThreadId(9))), vec!["All green."]);
    assert_eq!(r.open_threads(), vec![ThreadId(9)]);
}

#[test]
fn a_post_is_retried_once_only() {
    let mut r = flying();
    let post = r.turn_ended(TAB, ended("All green.")).remove(0);
    r.post_failed(post.clone(), ThreadState::Closed);
    assert!(r.post_failed(post, ThreadState::Closed).is_empty());
}

#[test]
fn told_words_are_shown_as_written_and_answers_keep_their_markdown() {
    let mut r = flying();
    assert_eq!(posts(&r.told(TAB, "a_b *c*".into())), ["a_b *c*"]);
    match &r.turn_ended(TAB, ended("**ok** done"))[..] {
        [Out::Post { text, .. }] => assert_eq!(text, "**ok** done"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn told_replies_in_the_tab_topic() {
    let mut r = flying();
    assert_eq!(
        posts(&r.told(TAB, "Model: Opus".into())),
        vec!["Model: Opus"]
    );
    assert!(r.told(TabId(9), "nobody".into()).is_empty());
}

#[test]
fn the_same_turn_end_is_posted_once() {
    let mut r = flying();
    let end = TurnEnd {
        text: Some("All green.".into()),
        error: None,
        at: Some(("c1".into(), 4)),
    };
    assert_eq!(posts(&r.turn_ended(TAB, end.clone())), vec!["All green."]);
    assert!(r.turn_ended(TAB, end).is_empty());
    let next = TurnEnd {
        text: Some("Done.".into()),
        error: None,
        at: Some(("c1".into(), 9)),
    };
    assert_eq!(posts(&r.turn_ended(TAB, next)), vec!["Done."]);
}

#[test]
fn a_topic_that_cant_be_made_lands_its_tab() {
    let mut r = Remote::new(
        Pairing {
            chat: crate::fixture::CHAT,
            user: crate::fixture::YOU,
            app: crate::ChatKind::Telegram,
        },
        1,
    );
    r.tab_on(TAB, "api-refactor", "claude");
    r.turn_ended(TAB, ended("All green."));
    assert!(r.thread_failed(TAB).is_empty());
    assert!(r.remote_tabs().is_empty());
    // On again: a new try at its topic.
    assert!(matches!(
        &r.tab_on(TAB, "api-refactor", "claude")[..],
        [Out::MakeThread { .. }]
    ));
}

#[test]
fn a_discord_answer_over_1900_goes_as_a_file() {
    let mut r = flying_on(ChatKind::Discord);
    assert!(matches!(
        &r.turn_ended(TAB, ended(&"b".repeat(1901)))[..],
        [Out::Post { file: Some((name, _)), .. }] if name == "output.md"
    ));
    assert!(matches!(
        &r.turn_ended(TAB, ended(&"c".repeat(1900)))[..],
        [Out::Post { file: None, .. }]
    ));
}
