use super::*;

fn you(id: Option<&str>, taken: bool) -> Item {
    Item::You {
        text: "fix it".into(),
        attachments: Vec::new(),
        id: id.map(str::to_string),
        taken,
        to: None,
    }
}

fn notice(t: &str) -> Item {
    Item::Notice(t.into())
}

const CLAUDE: Branching = Branching {
    rewind: true,
    fork: true,
    files: true,
};
const NONE: Branching = Branching {
    rewind: false,
    fork: false,
    files: false,
};

#[test]
fn a_read_message_offers_copy_rewind_and_fork_and_an_unread_one_copy_only() {
    assert_eq!(
        hover_actions(&you(Some("u1"), true), CLAUDE),
        [Hover::Copy, Hover::Rewind, Hover::Fork]
    );
    assert_eq!(
        hover_actions(&you(Some("u1"), false), CLAUDE),
        [Hover::Copy],
        "not echoed yet"
    );
    assert_eq!(
        hover_actions(&you(None, true), CLAUDE),
        [Hover::Copy],
        "no id"
    );
    assert!(hover_actions(&notice("x"), CLAUDE).is_empty());
}

#[test]
fn an_agent_that_cannot_go_back_offers_edit() {
    assert_eq!(
        hover_actions(&you(None, true), NONE),
        [Hover::Copy, Hover::Edit]
    );
    assert_eq!(
        hover_actions(&you(None, false), NONE),
        [Hover::Copy, Hover::Edit]
    );
}

#[test]
fn the_rewind_tip_says_whether_files_go_back_too() {
    assert_eq!(
        hover_tip(Hover::Rewind, true, None),
        "Rewind chat and files to here"
    );
    assert_eq!(
        hover_tip(Hover::Rewind, false, None),
        "Rewind the chat to here (files stay as they are)"
    );
    assert_eq!(
        hover_tip(Hover::Fork, true, None),
        "Fork from here into a new tab"
    );
    assert_eq!(
        hover_tip(Hover::Edit, false, Some("own words")),
        "own words"
    );
}

#[test]
fn the_stopped_notice_links_to_rewind_until_the_next_send() {
    let items = vec![you(Some("u1"), true), notice("Hi"), notice(STOPPED_NOTICE)];
    assert_eq!(stopped_link(&items, Some(0), CLAUDE), Some(2));
    assert_eq!(stopped_link(&items, Some(0), NONE), None, "agy: no link");
    // The next message is the latest: the old stop links no more.
    let mut sent = items.clone();
    sent.push(you(Some("u2"), false));
    assert_eq!(stopped_link(&sent, Some(3), CLAUDE), None);
    // A stop before your message was read: nothing to rewind to.
    let unread = vec![you(Some("u1"), false), notice(STOPPED_NOTICE)];
    assert_eq!(stopped_link(&unread, Some(0), CLAUDE), None);
    assert_eq!(stopped_link(&items, None, CLAUDE), None);
}

/// The latest-prompt strip's Rewind (the opens fixed, 2026-11-23): after a stop, in Main,
/// for the message the "Stopped" notice offers, while the provider can rewind and the
/// message was read; gone after the next send, in a lane's view and in a paused tab.
#[test]
fn the_strip_offers_rewind_while_the_stopped_notice_does() {
    let items = vec![you(Some("u1"), true), notice("Hi"), notice(STOPPED_NOTICE)];
    assert_eq!(strip_rewind(&items, Some(0), CLAUDE, true, false), Some(0));
    assert_eq!(
        strip_rewind(&items, Some(0), NONE, true, false),
        None,
        "agy"
    );
    assert_eq!(
        strip_rewind(&items, Some(0), CLAUDE, false, false),
        None,
        "a lane's view"
    );
    assert_eq!(
        strip_rewind(&items, Some(0), CLAUDE, true, true),
        None,
        "a paused tab"
    );
    let mut sent = items.clone();
    sent.push(you(Some("u2"), false));
    assert_eq!(strip_rewind(&sent, Some(3), CLAUDE, true, false), None);
    let unread = vec![you(Some("u1"), false), notice(STOPPED_NOTICE)];
    assert_eq!(strip_rewind(&unread, Some(0), CLAUDE, true, false), None);
}

#[test]
fn a_fork_is_titled_after_its_source_and_counts_on() {
    assert_eq!(fork_title("Fix the tests"), "Fix the tests (fork)");
    assert_eq!(fork_title("Fix the tests (fork)"), "Fix the tests (fork 2)");
    assert_eq!(
        fork_title("Fix the tests (fork 2)"),
        "Fix the tests (fork 3)"
    );
    assert_eq!(fork_title("Odd (fork x)"), "Odd (fork x) (fork)");
}

#[test]
fn a_fork_tip_names_its_source_and_message() {
    assert_eq!(
        fork_tip("Claude", "\nadd a test\nmore"),
        "Forked from Claude at \u{201c}add a test\u{201d}"
    );
    let long = "a".repeat(50);
    assert_eq!(
        fork_tip("Claude", &long),
        format!("Forked from Claude at \u{201c}{}…\u{201d}", "a".repeat(40))
    );
    assert_eq!(
        shares_folder("Claude"),
        "Shares the folder with Claude: both agents can edit the same files."
    );
}

fn answer(can: bool, files: &[&str], lines: Option<(u64, u64)>) -> FileRewind {
    FileRewind {
        can_rewind: can,
        error: None,
        files: files.iter().map(|f| f.to_string()).collect(),
        insertions: lines.map(|l| l.0),
        deletions: lines.map(|l| l.1),
    }
}

#[test]
fn no_file_changed_rewinds_in_one_click() {
    assert_eq!(
        confirm_for(true, Some(&answer(true, &[], None)), true),
        None
    );
    assert_eq!(
        confirm_for(true, Some(&answer(false, &[], None)), true),
        None,
        "it can't tell: nothing to undo"
    );
    assert_eq!(confirm_for(true, None, true), None, "no answer in time");
    assert_eq!(
        confirm_for(false, None, false),
        None,
        "an agent that can't undo files never asks"
    );
}

#[test]
fn changed_files_the_agent_can_undo_ask_with_three_buttons() {
    let ask = confirm_for(
        true,
        Some(&answer(true, &["a.rs", "b.rs"], Some((12, 4)))),
        true,
    )
    .expect("a sheet");
    assert_eq!(ask.title, "Rewind to this message?");
    assert_eq!(
        ask.detail,
        "The agent changed 2 files after it (+12 \u{2212}4). Undo those changes too, or keep \
             them and rewind only the chat."
    );
    assert_eq!(
        ask.buttons,
        ["Rewind and Undo Changes", "Rewind Chat Only", "Cancel"]
    );
    assert_eq!((ask.undo, ask.chat), (Some(0), 1));
    let one = confirm_for(true, Some(&answer(true, &["a.rs"], None)), true).unwrap();
    assert!(one.detail.starts_with("The agent changed 1 file after it."));
}

#[test]
fn changed_files_the_agent_cannot_undo_say_so() {
    let ask =
        confirm_for(true, Some(&answer(false, &["a.rs"], Some((1, 0)))), true).expect("a sheet");
    assert_eq!(
        ask.detail,
        "The agent changed 1 file after it (+1 \u{2212}0). It can't undo file changes from \
             fuxx, so they stay as they are. You can revert them in Changes."
    );
    assert_eq!(ask.buttons, ["Rewind Chat", "Cancel"]);
    assert_eq!((ask.undo, ask.chat), (None, 0));
}

#[test]
fn without_a_process_the_files_may_have_changed() {
    let ask = confirm_for(true, None, false).expect("a sheet");
    assert!(
        ask.detail
            .starts_with("The agent may have changed files after it.")
    );
    assert_eq!(ask.undo, Some(0));
}

#[test]
fn the_pick_moves_between_messages_that_can_be_rewound() {
    let items = vec![
        you(Some("u1"), true),
        notice("a"),
        you(Some("u2"), false),
        you(Some("u3"), true),
        notice("b"),
    ];
    assert_eq!(pick_start(&items), Some(3));
    assert_eq!(pick_step(&items, 3, true), Some(0), "skips the unread one");
    assert_eq!(pick_step(&items, 0, true), None);
    assert_eq!(pick_step(&items, 0, false), Some(3));
    assert_eq!(pick_step(&items, 3, false), None);
    assert_eq!(pick_start(&[notice("a")]), None);
}

#[test]
fn esc_twice_is_two_within_400_ms() {
    let t = Instant::now();
    assert!(double_esc(Some(t), t + Duration::from_millis(400)));
    assert!(!double_esc(Some(t), t + Duration::from_millis(401)));
    assert!(!double_esc(None, t));
}
