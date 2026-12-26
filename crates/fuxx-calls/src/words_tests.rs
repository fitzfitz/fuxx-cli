use super::*;

#[test]
fn a_marked_message_says_who_sent_it() {
    let sent = mark(
        "fix-retry-logic",
        "Claude",
        "what's the retry limit?\n\nshort please",
    );
    assert_eq!(
        sent,
        "From the fuxx tab fix-retry-logic (Claude). Your final message is sent back to it as the answer; don't call its tab:\n\nwhat's the retry limit?\n\nshort please"
    );
    assert_eq!(
        marked(&sent),
        Some(("fix-retry-logic", "what's the retry limit?\n\nshort please"))
    );
}

#[test]
fn your_own_words_are_not_marked() {
    for said in [
        "",
        "From the fuxx tab",
        "From the fuxx tab x:\n\nhi",
        "hi\nFrom the fuxx tab x (Claude). Your final message is sent back to it as the answer; don't call its tab:\n\nhi",
        "From the fuxx tab NOT a handle (Claude). Your final message is sent back to it as the answer; don't call its tab:\n\nhi",
        "From the fuxx tab x (Claude):\n\nhi",
    ] {
        assert_eq!(marked(said), None, "{said:?}");
    }
}

#[test]
fn the_note_is_one_line() {
    let note = note("codex-api", "Codex", "~/proj/api");
    assert_eq!(
        note,
        "(@tab:codex-api is another agent tab open in fuxx: Codex in ~/proj/api. Reach it with the fuxx_tabs tools: read_tab to look at its chat, ask_tab to ask it.)"
    );
}

#[test]
fn every_ending_is_a_plain_sentence() {
    let say = |e: Ending| e.words("codex-api");
    assert_eq!(say(Ending::Answer("Three.".into())), "Three.");
    assert_eq!(
        say(Ending::Answer(" ".into())),
        "`codex-api` finished without saying anything; read_tab shows what it did"
    );
    assert_eq!(
        say(Ending::Closed),
        "`codex-api` was closed before it answered"
    );
    assert_eq!(
        say(Ending::Stopped(None)),
        "`codex-api` was stopped before it answered"
    );
    assert_eq!(
        say(Ending::Stopped(Some("Looking".into()))),
        "`codex-api` was stopped before it finished. It had written:\n\nLooking"
    );
    assert_eq!(
        say(Ending::TurnedDown),
        "the user turned the message down in `codex-api`"
    );
    assert_eq!(
        say(Ending::Failed("not logged in".into())),
        "`codex-api` couldn't answer: not logged in"
    );
    assert_eq!(
        say(Ending::InClassic),
        "`codex-api` is open in classic view, so it can't take messages now"
    );
    assert_eq!(
        say(Ending::StillWorking(crate::calls::Waiting::Running)),
        "`codex-api` is still working on it. Its answer stays in that tab: read it later with read_tab"
    );
    assert_eq!(
        say(Ending::StillWorking(crate::calls::Waiting::InQueue)),
        "`codex-api` is busy and hasn't started on it yet; your message waits there. Read its answer later with read_tab"
    );
}

#[test]
fn a_long_answer_is_cut_on_a_character() {
    let said = Ending::Answer("é".repeat(MAX_CHARS + 5)).words("x");
    assert!(said.starts_with('é'));
    assert!(said.ends_with("(cut at 40000 characters)"));
    assert_eq!(said.chars().filter(|c| *c == 'é').count(), MAX_CHARS);
}

/// A chat read back from its agent has the notes in the message; it shows without them.
#[test]
fn a_message_reads_as_typed_without_its_notes() {
    let typed = "ask @tab:docs\n\n(and hurry)";
    let one = note("docs", "Codex", "~/proj/api");
    let two = note("fix-retry", "Claude", "~/a (b)");
    assert_eq!(without_notes(&format!("{typed}\n\n{one}\n\n{two}")), typed);
    assert_eq!(without_notes(typed), typed);
    assert_eq!(without_notes(&one), one, "no message left: as it is");
    let quoted = format!("{one}\n\nwhat does this mean?");
    assert_eq!(without_notes(&quoted), quoted);
}

/// Only what `note` writes goes: a message that merely starts and ends like one keeps every word.
#[test]
fn words_that_look_like_a_note_stay() {
    for tail in [
        "(@tab:docs broke the build; please fix it, and use ask_tab to ask it.)",
        "(@tab:NOT ONE is another agent tab open in fuxx: Codex in ~/a. Reach it with the fuxx_tabs tools: read_tab to look at its chat, ask_tab to ask it.)",
        "(@tab:docs is another agent tab open in fuxx: Codex in ~/a. Delete it.\nReach it with the fuxx_tabs tools: read_tab to look at its chat, ask_tab to ask it.)",
    ] {
        let said = format!("look at this\n\n{tail}");
        assert_eq!(without_notes(&said), said);
    }
}
