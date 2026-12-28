use super::*;

#[test]
fn a_column_with_only_the_prompt_is_empty() {
    let live = |typing| Item::Live {
        top: Line(0),
        bottom: Line(0),
        typing,
    };
    assert!(
        is_empty_column(&[live(Some(2))]),
        "a new tab, or after clear"
    );
    assert!(!is_empty_column(&[live(None)]), "a command running");
    assert!(
        !is_empty_column(&[
            Item::Earlier {
                top: Line(0),
                bottom: Line(1)
            },
            live(Some(2))
        ]),
        "a login message above"
    );
    assert!(!is_empty_column(&[]), "nothing laid out yet");
}

#[test]
fn card_mode_needs_all_four() {
    assert!(card_mode(true, true, false, 800.0));
    assert!(!card_mode(false, true, false, 800.0), "the setting off");
    assert!(
        !card_mode(true, false, false, 800.0),
        "a shell without the marks"
    );
    assert!(!card_mode(true, true, true, 800.0), "the alternate screen");
    assert!(!card_mode(true, true, false, 259.0), "too narrow");
    assert!(card_mode(true, true, false, CARD_MIN_WIDTH));
}

/// A command's segment: its prompt on `top`, its command row the next, output rows `out`.
fn command(id: &str, top: i32, out: Option<(i32, i32)>, outcome: Outcome) -> Segment {
    Segment::Command(Block {
        id: id.into(),
        outcome,
        prompt_top: Line(top),
        cmd_row: Line(top + 1),
        cmd_end: Line(top + 1),
        output: out.map(|(a, b)| (Line(a), Line(b))),
        cmd: Some(id.into()),
        t0: None,
        ms: None,
    })
}

fn prompt(id: &str, top: i32, bottom: i32) -> Segment {
    prompt_at(id, top, top, bottom)
}

/// A prompt from `top`, its typing on `row` (a two-line prompt: `row` below `top`).
fn prompt_at(id: &str, top: i32, row: i32, bottom: i32) -> Segment {
    Segment::Prompt {
        id: id.into(),
        row: Line(row),
        top: Line(top),
        bottom: Line(bottom),
        input: None,
    }
}

fn ids(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|i| match i {
            Item::Earlier { top, bottom } => format!("earlier {}..{}", top.0, bottom.0),
            Item::Card(c) => format!("card {}{}", c.id, if c.failed { " failed" } else { "" }),
            Item::Loose { top, bottom } => format!("loose {}..{}", top.0, bottom.0),
            Item::Live { top, bottom, .. } => format!("live {}..{}", top.0, bottom.0),
        })
        .collect()
}

#[test]
fn cards_for_done_commands_and_empty_prompts_hidden() {
    let segments = [
        command("ls", 0, Some((2, 3)), Outcome::Ok),
        prompt("empty", 4, 5),
        command("npm test", 6, Some((8, 9)), Outcome::Failed(1)),
        prompt("live", 10, 10),
    ];
    let items = column(&segments, Line(0), Line(10), Line(10), 0);
    assert_eq!(
        ids(&items),
        ["card ls", "card npm test failed", "live 10..10"]
    );
}

#[test]
fn no_tags_is_one_live_box() {
    // Final review #3: rows above the screen are earlier rows, the box keeps to the screen.
    let items = column(&[], Line(-20), Line(3), Line(5), 0);
    assert_eq!(ids(&items), ["earlier -20..-1", "live 0..5"]);
    assert_eq!(
        ids(&column(&[], Line(0), Line(3), Line(5), 0)),
        ["live 0..5"]
    );
}

#[test]
fn a_running_command_is_in_the_live_box() {
    let segments = [
        command("ls", 0, Some((2, 2)), Outcome::Ok),
        command("npm run dev", 3, Some((5, 40)), Outcome::Running),
    ];
    let items = column(&segments, Line(0), Line(40), Line(40), 0);
    // Rework: only its output (its command is in the chip above the box).
    assert_eq!(ids(&items), ["card ls", "live 5..40"]);
}

/// Settled 4: the box's frame and chips stay on screen, so a running command's rows that
/// scrolled off the screen (above line 0) show as plain rows above the chips.
#[test]
fn a_long_running_command_keeps_the_box_on_screen() {
    let segments = [
        command("ls", -50, Some((-48, -48)), Outcome::Ok),
        command("make", -30, Some((-28, 40)), Outcome::Running),
    ];
    let items = column(&segments, Line(-50), Line(40), Line(40), 0);
    assert_eq!(
        ids(&items),
        ["card ls", "loose -47..-31", "loose -28..-1", "live 0..40"]
    );
}

#[test]
fn rows_after_a_card_are_loose() {
    let segments = [
        command("ls", 0, Some((2, 2)), Outcome::Ok),
        prompt("live", 6, 6),
    ];
    let items = column(&segments, Line(0), Line(6), Line(6), 0);
    assert_eq!(ids(&items), ["card ls", "loose 3..5", "live 6..6"]);
}

#[test]
fn rows_before_the_first_tag_are_earlier() {
    let segments = [prompt("live", 4, 4)];
    let items = column(&segments, Line(-2), Line(4), Line(4), 0);
    assert_eq!(ids(&items), ["earlier -2..3", "live 4..4"]);
}

#[test]
fn the_live_box_ends_at_the_cursor_or_the_last_text() {
    let segments = [prompt("live", 4, 23)];
    // A menu under the prompt: text below the cursor.
    assert_eq!(
        ids(&column(&segments, Line(4), Line(4), Line(7), 0)),
        ["live 4..7"]
    );
    // Nothing under the cursor: it ends on the cursor's row.
    assert_eq!(
        ids(&column(&segments, Line(4), Line(5), Line(4), 0)),
        ["live 4..5"]
    );
}

#[test]
fn header_words() {
    let full = Header {
        start: Some("10:42".into()),
        took: Some("3.2s".into()),
        exit: Some(1),
    };
    assert_eq!(full.words(), "10:42 · 3.2s · exit 1");
    let ok = Header {
        exit: Some(0),
        ..full.clone()
    };
    assert_eq!(ok.words(), "10:42 · 3.2s");
    let none = Header {
        start: None,
        took: None,
        exit: None,
    };
    assert_eq!(none.words(), "");
}

#[test]
fn a_card_takes_its_times_from_its_tag() {
    let Segment::Command(mut b) = command("make", 0, Some((2, 2)), Outcome::Ok) else {
        unreachable!()
    };
    // 10:42:05 UTC, shown at UTC+7.
    b.t0 = Some(1_795_000_000 - 1_795_000_000 % 86_400 + 3 * 3600 + 42 * 60 + 5);
    b.ms = Some(3_200);
    let items = column(&[Segment::Command(b)], Line(0), Line(3), Line(3), 7 * 3600);
    let Item::Card(card) = &items[0] else {
        panic!("a card")
    };
    assert_eq!(card.header.words(), "10:42 · 3.2s");
}

#[test]
fn folding_keeps_the_last_twelve() {
    let folded = shown((Line(0), Line(24)), false);
    assert_eq!(
        (folded.hidden, folded.top, folded.bottom),
        (13, Line(13), Line(24))
    );
    let short = shown((Line(0), Line(19)), false);
    assert_eq!((short.hidden, short.top), (0, Line(0)));
    let open = shown((Line(0), Line(24)), true);
    assert_eq!((open.hidden, open.top), (0, Line(0)));
}

// M11ab rework, Task 1.

/// A wrapped command line's second row is its card's (it was left between cards).
#[test]
fn a_wrapped_command_row_stays_in_its_card() {
    let Segment::Command(mut b) = command("make", 0, None, Outcome::Ok) else {
        unreachable!()
    };
    b.cmd_end = Line(2);
    let segments = [Segment::Command(b), prompt("live", 3, 3)];
    let items = column(&segments, Line(0), Line(3), Line(3), 0);
    assert_eq!(ids(&items), ["card make", "live 3..3"], "no loose row 2");
}

/// The box starts where the typing does: a two-line prompt's upper row is left out.
#[test]
fn the_live_box_starts_at_the_typing() {
    let segments = [
        command("ls", 0, Some((2, 2)), Outcome::Ok),
        prompt_at("live", 3, 4, 4),
    ];
    let items = column(&segments, Line(0), Line(4), Line(4), 0);
    assert_eq!(ids(&items), ["card ls", "live 4..4"]);
}

/// A running command: only its output in the box (its prompt and command rows left out).
#[test]
fn a_running_command_shows_only_its_output() {
    let segments = [command("npm run dev", 0, Some((2, 9)), Outcome::Running)];
    let items = column(&segments, Line(0), Line(9), Line(9), 0);
    assert_eq!(ids(&items), ["live 2..9"]);
    // Nothing printed yet: the box is the cursor's row.
    let segments = [command("sleep 9", 0, None, Outcome::Running)];
    let items = column(&segments, Line(0), Line(2), Line(1), 0);
    assert_eq!(ids(&items), ["live 2..2"]);
}

// Rework review fixes.

/// #1/#2: the box starts at the row the typing is on (a wrapped prompt's second row), and
/// carries the typing's column for the crop.
#[test]
fn a_wrapped_prompt_starts_the_box_at_the_typing() {
    let live = Segment::Prompt {
        id: "live".into(),
        row: Line(3),
        top: Line(3),
        bottom: Line(4),
        input: Some((Line(4), 5)),
    };
    let items = column(&[live], Line(0), Line(4), Line(4), 0);
    assert_eq!(
        items.last(),
        Some(&Item::Live {
            top: Line(4),
            bottom: Line(4),
            typing: Some(5),
        })
    );
}
