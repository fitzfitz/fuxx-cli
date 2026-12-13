#[test]
fn the_thinking_line_fades_in_late_and_lands_on_full() {
    assert_eq!(thinking_opacity(0.0), 0.0);
    assert_eq!(
        thinking_opacity(chat::THINKING_HOLD * 0.9),
        0.0,
        "held while short gaps pass"
    );
    let mid = thinking_opacity(0.7);
    assert!(mid > 0.0 && mid < 1.0, "easing in: {mid}");
    // The fade's tail is exactly full: a frame kept from it (a cached view) equals the last.
    assert_eq!(thinking_opacity(0.95), 1.0);
    assert_eq!(thinking_opacity(1.0), 1.0);
}

use super::*;
use fuxx_agent::agent_conversation::{Answer, Item};

fn you() -> Item {
    Item::You {
        text: "hi".into(),
        attachments: Vec::new(),
        id: None,
        taken: false,
        to: None,
    }
}

fn said(done: bool) -> Item {
    Item::Agent {
        message: "m".into(),
        text: "text".into(),
        done,
        parent: None,
        ends_turn: false,
    }
}

fn tool(id: &str, parent: Option<&str>, running: bool) -> Item {
    Item::Tool {
        id: id.into(),
        name: "Bash".into(),
        summary: "ls".into(),
        parent: parent.map(String::from),
        running,
        ok: (!running).then_some(true),
        result: String::new(),
        detail: None,
        output: None,
        dropped_lines: 0,
        activity: None,
    }
}

fn asking(answered: bool) -> Item {
    Item::Permission {
        id: "p".into(),
        tool: "Bash".into(),
        what: "ls".into(),
        detail: String::new(),
        always: None,
        about: None,
        answer: answered.then_some(Answer::Allowed),
        by: None,
        plan: None,
    }
}

fn question(by: Option<&str>, open: bool) -> Item {
    Item::Question {
        id: "q".into(),
        questions: Vec::new(),
        reply: (!open).then_some(fuxx_agent::agent_conversation::Reply::Skipped),
        by: by.map(String::from),
    }
}

/// Batch 3, chore 8: an open question waits at the end of whichever view is shown, like a
/// permission; once answered it stays in Main's and its own lane's. It is the agent's, and
/// nothing else moves while it waits.
#[test]
fn an_open_question_shows_in_every_view_at_the_end() {
    use fuxx_agent::agent_lanes::View;
    let lane = View::Lane("agent1".into());
    let items = [
        you(),
        tool("agent1", None, true),
        question(None, true),
        tool("r1", Some("agent1"), false),
    ];
    assert_eq!(rows_of(&items, &View::Main, &["agent1"]), [0, 1, 2]);
    assert_eq!(
        rows_of(&items, &lane, &["agent1"]),
        [3, 2],
        "the open one last"
    );
    let answered = [
        items[0].clone(),
        items[1].clone(),
        question(None, false),
        items[3].clone(),
    ];
    assert_eq!(
        rows_of(&answered, &lane, &["agent1"]),
        [3],
        "answered: Main's only"
    );
    let own = [items[1].clone(), question(Some("agent1"), false)];
    assert_eq!(
        rows_of(&own, &lane, &["agent1"]),
        [1],
        "its own lane keeps it"
    );
    assert!(agent_side(&question(None, true)));
    assert_eq!(avatar_top(&question(None, true)), 16.0);
    assert_eq!(avatar_top(&question(None, false)), 2.0);
    assert!(!shows_thinking(true, &[you(), question(None, true)]));
    assert!(!shows_thinking_in(
        true,
        &[you(), question(None, true)],
        &[0, 1]
    ));
    assert!(!shows_thinking(true, &[you(), question(None, false)]));
}

#[test]
fn each_view_has_its_own_rows() {
    use fuxx_agent::agent_lanes::View;
    let items = [
        you(),
        tool("agent1", None, true),
        tool("r1", Some("agent1"), false),
        said(true),
        tool("r2", Some("agent1"), true),
        tool("orphan", Some("gone"), false),
    ];
    assert_eq!(
        rows_of(&items, &View::Main, &["agent1"]),
        [0, 1, 3, 5],
        "a lane's steps aren't Main's rows; a step whose parent is gone is"
    );
    // Review 8: a Task whose subagent never became a lane keeps its steps in Main.
    assert_eq!(rows_of(&items, &View::Main, &[]), [0, 1, 2, 3, 4, 5]);
    // Review 6: a question from elsewhere sits at the end of the shown lane.
    let mut with_ask = items.to_vec();
    with_ask.insert(3, asking(false));
    assert_eq!(
        rows_of(&with_ask, &View::Lane("agent1".into()), &["agent1"]),
        [2, 5, 3],
        "the open question last"
    );
    assert_eq!(
        rows_of(&items, &View::Lane("agent1".into()), &["agent1"]),
        [2, 4]
    );
    assert!(rows_of(&items, &View::Lane("nobody".into()), &["agent1"]).is_empty());
    // The helpers read the view's rows: in the lane, r2 follows r1 as one group.
    let lane = rows_of(&items, &View::Lane("agent1".into()), &["agent1"]);
    assert_eq!(
        group_shape_at(&items, &lane, 0, &|_| false),
        Some(Shape::First)
    );
    assert_eq!(
        group_shape_at(&items, &lane, 1, &|_| false),
        Some(Shape::Last)
    );
    assert_eq!(gap_before_at(&items, &lane, 0), chat::FIRST_TOP);
    assert!(shows_avatar_at(&items, &lane, 0));
    // A row's print knows which item it draws.
    let main = rows_of(&items, &View::Main, &["agent1"]);
    let v = |ix: usize| ix as u64;
    assert_ne!(
        row_print_at(&items, &v, &main, 1, false, &|_| false),
        row_print_at(&items, &v, &main, 2, false, &|_| false)
    );
}

#[test]
fn a_run_of_tools_is_one_group_and_steps_are_skipped() {
    let items = vec![
        said(true),
        tool("a", None, false),
        tool("b", None, false),
        tool("s", Some("b"), false),
        tool("c", None, false),
        said(true),
        tool("d", None, false),
    ];
    assert_eq!(group_shape(&items, 0, &|_| false), None, "not a tool");
    assert_eq!(group_shape(&items, 1, &|_| false), Some(Shape::First));
    assert_eq!(
        group_shape(&items, 2, &|_| false),
        Some(Shape::Middle),
        "its step doesn't break it"
    );
    assert_eq!(group_shape(&items, 4, &|_| false), Some(Shape::Last));
    assert_eq!(group_shape(&items, 6, &|_| false), Some(Shape::Solo));
}

#[test]
fn gaps_follow_the_item_before() {
    let items = vec![
        you(),
        said(true),
        tool("a", None, false),
        tool("b", None, false),
        said(true),
        said(true),
        Item::Notice("n".into()),
        you(),
        Item::Todo(Vec::new()),
    ];
    assert_eq!(gap_before(&items, 0), chat::FIRST_TOP);
    assert_eq!(gap_before(&items, 1), chat::GAP_TURN, "the reply after you");
    assert_eq!(gap_before(&items, 2), chat::GAP_TEXT_TOOL);
    assert_eq!(gap_before(&items, 3), chat::GAP_STACK, "tool after tool");
    assert_eq!(gap_before(&items, 4), chat::GAP_TEXT_TOOL);
    assert_eq!(gap_before(&items, 5), chat::GAP_ITEM, "text after text");
    assert_eq!(gap_before(&items, 6), chat::GAP_NOTICE);
    assert_eq!(gap_before(&items, 7), chat::GAP_TURN, "you");
    assert_eq!(
        gap_before(&items, 8),
        chat::GAP_TURN,
        "the first reply item after you"
    );
}

#[test]
fn the_avatar_starts_each_run_of_the_agent_s_items() {
    let items = vec![
        said(true),
        tool("a", None, false),
        you(),
        tool("b", None, false),
    ];
    assert!(shows_avatar(&items, 0));
    assert!(!shows_avatar(&items, 1));
    assert!(!shows_avatar(&items, 2), "yours has none");
    assert!(shows_avatar(&items, 3));
    assert_eq!(avatar_top(&said(true)), 2.0);
    assert_eq!(avatar_top(&tool("x", None, false)), 6.0);
    assert_eq!(avatar_top(&Item::Todo(Vec::new())), 11.0);
    assert_eq!(avatar_top(&asking(false)), 16.0);
    assert_eq!(avatar_top(&asking(true)), 2.0);
}

/// Main draws no thinking line any more (the 2026-11-24 chores): the status strip over the
/// box says what it does, whatever moves in the chat.
#[test]
fn main_has_no_thinking_line() {
    assert!(!shows_thinking(true, &[you()]));
    assert!(!shows_thinking(true, &[you(), tool("a", None, false)]));
    assert!(!shows_thinking(true, &[you(), said(true)]));
}

/// Your word (2026-11-21): "thinking change to cultivating…".
#[test]
fn the_waiting_line_says_cultivating() {
    assert_eq!(THINKING_WORD, "Cultivating…");
}

#[test]
fn a_summary_equal_to_the_name_is_not_said_twice() {
    assert!(!summary_shown("Skill", "Skill"));
    assert!(!summary_shown("Skill", ""));
    assert!(summary_shown("Bash", "ls"));
}

#[test]
fn a_row_is_laid_out_again_when_its_neighbours_change_it() {
    let one = vec![said(true), tool("a", None, false)];
    let two = vec![said(true), tool("a", None, false), tool("b", None, false)];
    // The tool's shape went Solo → First, and it is no longer last.
    assert_ne!(row_print(&one, 1, false), row_print(&two, 1, false));
    // The text row before it: unchanged.
    assert_eq!(row_print(&one, 0, false), row_print(&two, 0, false));
    // The thinking line joins the last row.
    assert_ne!(row_print(&one, 1, false), row_print(&one, 1, true));
}

// ---- The latest-prompt strip (chore after M11ar) ----

#[test]
fn the_strip_line_is_one_line_cut_with_an_ellipsis() {
    assert_eq!(
        strip_line("  fix the\n\n  build   in\tcode/my-app  "),
        "fix the build in code/my-app"
    );
    assert_eq!(strip_line(""), "");
    assert_eq!(strip_line(" \n\t "), "");
    let long = "word ".repeat(200);
    let line = strip_line(&long);
    assert!(line.ends_with('\u{2026}'), "cut: {line:?}");
    assert_eq!(line.chars().count(), STRIP_CHARS + 1);
    assert!(!line.contains("  "));
    // Cut on a character, never inside one.
    let wide = "é".repeat(STRIP_CHARS + 5);
    assert_eq!(strip_line(&wide).chars().count(), STRIP_CHARS + 1);
    // Exactly the limit: nothing cut.
    let exact = "a".repeat(STRIP_CHARS);
    assert_eq!(strip_line(&exact), exact);
}

/// fuxx's icon set has no image glyph: a pasted image's marker stays as its text.
#[test]
fn the_strip_line_keeps_image_markers_as_text() {
    assert_eq!(
        strip_line("look at [Image #1]\nand [Image #2] please"),
        "look at [Image #1] and [Image #2] please"
    );
}

#[test]
fn the_strip_shows_only_while_your_message_is_above_the_view() {
    const COVER: f32 = 40.0;
    // No message of yours: never.
    assert!(!strip_shows(None, Some((9, 0.0)), None, COVER));
    // Not laid out yet: the scroll top isn't known.
    assert!(!strip_shows(Some(2), None, None, COVER));
    // It is the first row in sight, or under it: on screen.
    assert!(!strip_shows(Some(2), Some((2, 0.0)), Some(80.0), COVER));
    assert!(!strip_shows(Some(2), Some((1, 30.0)), None, COVER));
    // Scrolled past it: shown.
    assert!(strip_shows(Some(2), Some((3, 0.0)), None, COVER));
    // Mostly scrolled off: what is left of it sits under the strip.
    assert!(strip_shows(Some(2), Some((2, 41.0)), Some(80.0), COVER));
    assert!(!strip_shows(Some(2), Some((2, 39.0)), Some(80.0), COVER));
    // Its height not measured: kept hidden rather than guessed.
    assert!(!strip_shows(Some(2), Some((2, 41.0)), None, COVER));
}

/// The jumped-to message's highlight: full a moment, then gone, its last frame exactly none
/// (a frame kept from it equals the message at rest).
#[test]
fn the_jump_highlight_holds_then_fades_to_nothing() {
    assert_eq!(flash_strength(0.0), 1.0);
    assert_eq!(flash_strength(FLASH_HOLD * 0.9), 1.0, "held first");
    let mid = flash_strength(0.7);
    assert!(mid > 0.0 && mid < 1.0, "fading: {mid}");
    assert_eq!(flash_strength(1.0), 0.0);
}

/// The jump glides the last stretch only: from far down it starts within a little over a
/// screen of your message; a short way, it glides all of it.
#[test]
fn the_jump_glides_at_most_the_last_stretch() {
    assert_eq!(
        glide_from(5_000.0, 200.0, 400.0),
        200.0 + 400.0 * GLIDE_SCREENS
    );
    assert_eq!(glide_from(500.0, 200.0, 400.0), 500.0);
    let at = |t| glide_at(1_000.0, 200.0, t);
    assert_eq!(at(0.0), 1_000.0);
    assert_eq!(at(1.0), 200.0);
    assert!(at(0.5) < 600.0, "eases out: fast first");
}

/// Down to the chat's end ("Show in chat", the opens fixed, 2026-11-23): the same last
/// stretch, from above.
#[test]
fn a_glide_down_starts_within_the_last_stretch_too() {
    assert_eq!(
        glide_from(0.0, 5_000.0, 400.0),
        5_000.0 - 400.0 * GLIDE_SCREENS
    );
    assert_eq!(glide_from(4_800.0, 5_000.0, 400.0), 4_800.0);
}

#[test]
fn a_relay_shows_in_main_and_its_lane() {
    use fuxx_agent::agent_lanes::View;
    use fuxx_agent::providers::Event;
    use fuxx_agent::providers::test_support::{agent_call, started, sub_tool};
    let mut c = fuxx_agent::agent_conversation::Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(agent_call("t1"));
    c.apply(started("t1", "Explore"));
    c.apply(sub_tool("r1", "t1"));
    c.relay(
        "Also the docs".into(),
        Some("u2".into()),
        "t1".into(),
        false,
    );
    let relay = c.items().len() - 1;
    c.apply(sub_tool("r2", "t1"));
    let lanes = ["t1"];
    let main = rows_of(c.items(), &View::Main, &lanes);
    assert!(main.contains(&relay), "your bubble in Main");
    let lane = rows_of(c.items(), &View::Lane("t1".into()), &lanes);
    assert_eq!(
        lane.last(),
        Some(&relay),
        "last in its lane while undelivered"
    );
    assert_eq!(lane.len(), 3, "r1, r2 and the relay, once");
    c.apply(Event::PassedOn {
        call: "s1".into(),
        lane: "t1".into(),
    });
    c.apply(sub_tool("r3", "t1"));
    let lane = rows_of(c.items(), &View::Lane("t1".into()), &lanes);
    assert_eq!(
        lane[lane.len() - 2],
        relay,
        "delivered: it stays where it was, r3 after it"
    );
    // An about message is Main's only.
    c.relay("What did it find?".into(), None, "t1".into(), true);
    let about = c.items().len() - 1;
    let lane = rows_of(c.items(), &View::Lane("t1".into()), &lanes);
    assert!(!lane.contains(&about));
}
