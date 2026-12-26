use super::*;
use fuxx_agent::providers::Event;
use fuxx_calls::transcript::{Much, read};

fn call(c: &mut Conversation, message: &str) {
    c.you(words::mark("fix-retry-logic", "Claude", message), vec![]);
}

fn said(c: &mut Conversation, id: &str, text: &str) {
    c.apply(Event::MessageDone {
        message: id.into(),
        text: text.into(),
        parent: None,
    });
}

fn done(c: &mut Conversation, ok: bool, message: Option<&str>) {
    c.apply(Event::TurnDone {
        ok,
        message: message.map(str::to_string),
    });
}

#[test]
fn the_answer_is_the_turn_s_last_words() {
    let mut c = Conversation::new();
    c.you("before".into(), vec![]);
    said(&mut c, "m0", "An older answer.");
    done(&mut c, true, None);
    call(&mut c, "where is it?");
    said(&mut c, "m1", "Looking.");
    said(&mut c, "m2", "In api.rs.");
    done(&mut c, true, None);
    assert_eq!(ending_of(&c, false), Ending::Answer("In api.rs.".into()));
    // Nothing said in the call's turn: never the turn before it.
    call(&mut c, "again?");
    done(&mut c, true, None);
    assert_eq!(ending_of(&c, false), Ending::Answer(String::new()));
}

#[test]
fn a_note_of_yours_mid_call_keeps_the_answer() {
    let mut c = Conversation::new();
    call(&mut c, "where is it?");
    said(&mut c, "m1", "Looking.");
    c.you("check the tests too".into(), vec![]);
    said(&mut c, "m2", "In api.rs, and tested.");
    done(&mut c, true, None);
    let answer = Ending::Answer("In api.rs, and tested.".into());
    assert_eq!(ending_of(&c, false), answer);
}

#[test]
fn a_stopped_turn_gives_what_it_wrote_and_a_failed_one_says_why() {
    let mut c = Conversation::new();
    call(&mut c, "where is it?");
    assert_eq!(ending_of(&c, true), Ending::Stopped(None));
    said(&mut c, "m1", "Looking.");
    assert_eq!(
        ending_of(&c, true),
        Ending::Stopped(Some("Looking.".into()))
    );
    c.apply(Event::Error("out of credit".into()));
    done(&mut c, false, None);
    assert_eq!(ending_of(&c, false), Ending::Failed("out of credit".into()));
}

#[test]
fn a_subagent_s_words_are_not_the_answer() {
    let mut c = Conversation::new();
    call(&mut c, "where is it?");
    said(&mut c, "m1", "In api.rs.");
    c.apply(Event::MessageDone {
        message: "m2".into(),
        text: "sub words".into(),
        parent: Some("t1".into()),
    });
    done(&mut c, true, None);
    assert_eq!(ending_of(&c, false), Ending::Answer("In api.rs.".into()));
    assert!(!read(lines_of(c.items()), Much::All).contains("sub words"));
}

#[test]
fn a_chat_reads_as_its_messages_and_steps() {
    let mut c = Conversation::new();
    c.you("fix it".into(), vec!["api.rs".into()]);
    c.apply(Event::ToolStarted {
        id: "t1".into(),
        name: "Bash".into(),
        summary: "cargo test\n--all".into(),
        parent: None,
        detail: None,
        writes: vec![],
        texts: vec![],
    });
    said(&mut c, "m1", "Fixed.");
    let text = read(lines_of(c.items()), Much::All);
    assert_eq!(
        text,
        "User: fix it (with api.rs)\n\n- Bash cargo test (running)\n\nAgent: Fixed."
    );
}

#[test]
fn a_call_reads_as_its_message_wherever_fuxx_words_it() {
    let text = words::mark("api", "Codex", "review the parser\nplease");
    assert_eq!(said_in(&text), "review the parser\nplease");
    assert_eq!(said_in("review"), "review");
    let mut c = Conversation::new();
    assert_eq!(title_of(&c), None);
    c.you(text, vec![]);
    assert_eq!(title_of(&c).as_deref(), Some("review the parser"));
}

/// The file with a tab's secret: only you can read it, even over one left readable.
#[test]
fn the_tools_file_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fuxx_base::test_temp::dir("tools-file");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(TOOLS_FILE);
    std::fs::write(&path, "old").unwrap();
    write_private(&path, "{}").unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A call is shown whole: another agent's words are never cut to look shorter than what this one was told.
#[test]
fn a_call_that_ends_like_a_note_is_shown_whole() {
    let note = words::note("docs", "Codex", "~/proj/api");
    let message = format!("review it\n\n{note}");
    let text = words::mark("api", "Codex", &message);
    assert_eq!(said_in(&text), message);
    assert_eq!(said_in(&message), "review it");
}

/// Its message is gone (you took it back unread, or cleared the chat): never an older turn's words.
#[test]
fn a_call_no_longer_in_the_chat_has_no_answer() {
    let mut c = Conversation::new();
    c.you("before".into(), vec![]);
    said(&mut c, "m0", "An older answer.");
    done(&mut c, true, None);
    assert_eq!(ending_of(&c, false), Ending::TurnedDown);
    assert_eq!(ending_of(&c, true), Ending::Stopped(None));
}
