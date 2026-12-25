#[test]
fn a_column_with_only_the_prompt_is_empty() {
    use super::{Item, is_empty_column};
    use alacritty_terminal::index::Line;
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

/// A placeholder in `cols` cells: whole when it fits, else cut with "…" in the last cell;
/// nothing when there's no room.
#[test]
fn a_placeholder_fits_its_cells_with_an_ellipsis() {
    use super::fit_words;
    assert_eq!(fit_words("Type a command", 20), "Type a command");
    assert_eq!(fit_words("Type a command", 14), "Type a command");
    assert_eq!(fit_words("Type a command", 8), "Type a \u{2026}");
    assert_eq!(fit_words("Ask éé", 5), "Ask \u{2026}");
    assert_eq!(fit_words("Type", 1), "\u{2026}");
    assert_eq!(fit_words("Type", 0), "");
}
use super::*;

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

use alacritty_terminal::index::Line;
use fuxx_term::blocks::{Block, Outcome, Segment};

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

/// The folder-tab composer (the designer's details; your words: "can we update the design to
/// be more elegant?"): the context pills in a tab rising 25 above the box's top edge, 3 in
/// on every side; no pills, no tab; never wider than the box less 48.
#[test]
fn the_composer_tab_fits_its_pills() {
    // The gap above the inner box is the sides' (your report, 2026-11-22).
    assert_eq!(CTX_ROW, TAB_RISE + OUTER_INSET);
    assert_eq!(
        (TAB_RISE, PILL_H, TAB_PAD, PILL_GAP),
        (25.0, 22.0, 3.0, 4.0)
    );
    // A long folder or branch name ends in "…" (your words: "add max width on the folder and
    // branch, make it ellipsis").
    assert_eq!(PILL_MAX, 160.0);
    assert_eq!(composer_tab(0.0, 400.0), None);
    assert_eq!(
        composer_tab(120.0, 400.0),
        Some(2.0 * EDGE + 3.0 + 120.0 + 3.0)
    );
    assert_eq!(composer_tab(500.0, 400.0), Some(352.0));
}

#[test]
fn card_dims_are_the_box_inside() {
    // Rework: the inner box's inside: less the pane's padding, the outer box's edge and
    // inset and the inner box's edge and padding each side; the context row above.
    let pane = gpui::size(gpui::px(1000.0), gpui::px(700.0));
    let side = 2.0 * (EDGE + OUTER_INSET + INNER_PAD_X);
    let tall = EDGE + CTX_ROW + 2.0 * INNER_PAD_Y + OUTER_INSET + EDGE;
    let (w, h) = (1000.0 - 2.0 * 28.0 - side, 700.0 - 2.0 * 22.0 - tall);
    let dims = card_dims(pane, false, 8.0, 17.0);
    assert_eq!(
        (dims.cols, dims.rows),
        ((w / 8.0) as usize - INDENT_COLS, (h / 17.0) as usize)
    );
    // Chores: the inner box 5 pt in from the outer box (3 before; your words, 2026-11-22: "the
    // chat's inner and outer gap/padding is too small add more").
    assert_eq!(OUTER_INSET, 5.0);
    // Two columns kept for the `❯ ` the typing rows hang under (your words: "the second
    // line is supposed to align with the first line, the icon below should be empty").
    assert_eq!((dims.cols, dims.rows), (111, 35));
}

// M11ab Task 5: the cache, the layout, the rows a paint reads.

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use fuxx_term::blocks::{Tagger, advance, tag_id_at};
use fuxx_term::shell_marks::MarkScanner;

/// A 20 x 6 terminal with `history` lines of scrollback, fed through `advance`.
struct Sh {
    term: Term<VoidListener>,
    processor: Processor<StdSyncHandler>,
    tagger: Tagger,
    scanner: MarkScanner,
}

impl Sh {
    fn new(history: usize) -> Self {
        let config = Config {
            scrolling_history: history,
            ..fuxx_term::terminal::term_config()
        };
        Sh {
            term: Term::new(config, &TermDims { cols: 20, rows: 6 }, VoidListener),
            processor: Processor::new(),
            tagger: Tagger::new(),
            scanner: MarkScanner::new(),
        }
    }

    fn feed(&mut self, bytes: &[u8]) -> &mut Self {
        advance(
            &mut self.processor,
            &mut self.term,
            &mut self.tagger,
            &mut self.scanner,
            bytes,
        );
        self
    }

    fn prompt(&mut self) -> &mut Self {
        self.feed(b"\x1b]133;A\x07$ \x1b]133;B\x1b\\")
    }

    fn run(&mut self, cmd: &str) -> &mut Self {
        self.prompt()
            .feed(cmd.as_bytes())
            .feed(b"\r\n")
            .feed(format!("\x1b]133;C;cmdline_url={cmd}\x07").as_bytes())
    }

    fn command(&mut self, cmd: &str, output: &str) -> &mut Self {
        self.run(cmd)
            .feed(output.as_bytes())
            .feed(b"\x1b]133;D;0\x07")
    }
}

fn key(marks: u64, clears: u64) -> CacheKey {
    CacheKey {
        marks,
        clears,
        cols: 20,
        rows: 6,
        alt: false,
    }
}

fn card_ids(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Card(c) => Some(c.id.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn cards_rebuild_after_a_clear() {
    let mut sh = Sh::new(100);
    sh.command("ls", "a\r\n").command("pwd", "/\r\n").prompt();
    let mut cache = SegmentCache::default();
    assert_eq!(
        card_ids(&items_for(&sh.term, &mut cache, key(1, 0), 0)).len(),
        2
    );
    // `clear`: home, erase the screen, erase the scrollback; then the next prompt.
    sh.feed(b"\x1b[H\x1b[2J\x1b[3J").prompt();
    let items = items_for(&sh.term, &mut cache, key(2, 1), 0);
    assert!(
        matches!(items.as_slice(), [Item::Live { .. }]),
        "only the live box: {items:?}"
    );
}

/// The user's report (2026-11-21): macOS `clear` sends `ESC [ 3 J` first, then
/// `ESC [ H ESC [ 2 J`; alacritty's 2J scrolls the screen into the scrollback the 3J had
/// just emptied, so the first `clear` left everything. It clears all of it now.
#[test]
fn cards_rebuild_after_a_macos_clear() {
    let mut sh = Sh::new(100);
    sh.command("ls", "a\r\n").command("pwd", "/\r\n").prompt();
    let mut cache = SegmentCache::default();
    assert_eq!(
        card_ids(&items_for(&sh.term, &mut cache, key(1, 0), 0)).len(),
        2
    );
    sh.feed(b"\x1b[3J\x1b[H\x1b[2J").prompt();
    let items = items_for(&sh.term, &mut cache, key(2, 1), 0);
    assert!(
        matches!(items.as_slice(), [Item::Live { .. }]),
        "only the live box: {items:?}"
    );
}

#[test]
fn the_cache_keeps_cards_as_output_scrolls() {
    let mut sh = Sh::new(100);
    sh.command("ls", "a\r\n")
        .command("pwd", "/\r\n")
        .run("make");
    let mut cache = SegmentCache::default();
    let (_, rebuilt) = cache.segments(&sh.term, key(1, 0));
    assert!(rebuilt);
    for i in 0..30 {
        sh.feed(format!("out {i}\r\n").as_bytes());
    }
    // No new mark: the same key, and the cards are still where their tags are.
    let (segments, rebuilt) = cache.segments(&sh.term, key(1, 0));
    assert!(!rebuilt, "scrolling alone doesn't rebuild");
    for segment in &segments {
        if let Segment::Command(b) = segment {
            assert_eq!(
                tag_id_at(&sh.term, b.cmd_row).as_deref(),
                Some(b.id.as_str())
            );
        }
    }
}

#[test]
fn the_cache_rebuilds_when_the_scrollback_rotates() {
    let mut sh = Sh::new(10);
    sh.command("ls", "a\r\n")
        .command("pwd", "/\r\n")
        .run("make");
    let mut cache = SegmentCache::default();
    let _ = cache.segments(&sh.term, key(1, 0));
    // Past the 10-line cap (8 rows so far, 16 fit): 11 more drop the 3 oldest rows and move
    // every row up, `pwd`'s card still in the grid.
    for i in 0..11 {
        sh.feed(format!("out {i}\r\n").as_bytes());
    }
    assert_eq!(sh.term.grid().history_size(), 10, "at the cap");
    // Final review #7: the rotation is found by looking up from the newest card's old row
    // (no full walk), and the cached segments are shifted by it.
    let (segments, rebuilt) = cache.segments(&sh.term, key(1, 0));
    assert!(!rebuilt, "a rotation shifts the cache, no full walk");
    assert!(
        segments
            .iter()
            .any(|s| matches!(s, Segment::Command(b) if b.cmd.as_deref() == Some("pwd"))),
        "pwd's card is still read: {segments:?}"
    );
    for segment in &segments {
        if let Segment::Command(b) = segment {
            assert_eq!(
                tag_id_at(&sh.term, b.cmd_row).as_deref(),
                Some(b.id.as_str())
            );
        }
    }
}

fn a_card(output: Option<(i32, i32)>) -> Card {
    Card {
        id: "c".into(),
        header: Header {
            start: None,
            took: None,
            exit: Some(0),
        },
        cmd: Some("ls".into()),
        cmd_rows: (Line(1), Line(1)),
        output: output.map(|(a, b)| (Line(a), Line(b))),
        failed: false,
        outcome: Outcome::Ok,
    }
}

/// Chore 30: the fold row's words carry no arrow glyph; its chevron is an icon (up to fold
/// back, right to open the earlier lines).
#[test]
fn the_fold_row_is_words_and_a_chevron() {
    use fuxx_ui::icons::Icon;
    assert_eq!(
        fold_of(0),
        Fold {
            words: "Show less".into(),
            chevron: Icon::ChevronUp
        }
    );
    assert_eq!(
        fold_of(12),
        Fold {
            words: "12 earlier lines".into(),
            chevron: Icon::ChevronRight
        }
    );
}

#[test]
fn heights_add_up() {
    let lh = 17.0;
    // Rework: one surface, its padding around the header, the command and the output.
    let pad = SURF_PAD_TOP + SURF_PAD_BOTTOM;
    let frame = pad + OUT_GAP;
    let card = a_card(Some((2, 4)));
    assert_eq!(
        card_height(&card, false, lh),
        HEADER_H + lh + frame + 3.0 * lh
    );
    assert_eq!(card_height(&a_card(None), false, lh), HEADER_H + lh + pad);
    // 25 lines folded: the last 12 and the fold row; unfolded: all 25 and "Show less".
    let long = a_card(Some((0, 24)));
    assert_eq!(
        card_height(&long, false, lh),
        HEADER_H + lh + frame + 13.0 * lh
    );
    assert_eq!(
        card_height(&long, true, lh),
        HEADER_H + lh + frame + 26.0 * lh
    );
    let items = [
        Item::Card(card.clone()),
        Item::Live {
            top: Line(5),
            bottom: Line(6),
            typing: None,
        },
    ];
    let (placed, total) = layout(&items, &|_| false, lh);
    assert_eq!(placed[0].top, 0.0);
    assert_eq!(placed[1].top, card_height(&card, false, lh) + CARD_GAP);
    assert_eq!(total, placed[1].top + COMPOSER_FRAME + 2.0 * lh);
}

#[test]
fn only_visible_rows_are_read() {
    let lh = 17.0;
    let rows = visible_rows(-100_000.0, 10_000, lh, (0.0, 600.0));
    assert!(rows.len() <= (600.0 / lh) as usize + 2, "{rows:?}");
    assert!(!rows.is_empty());
    assert_eq!(visible_rows(0.0, 5, lh, (0.0, 600.0)), 0..5);
    assert_eq!(visible_rows(700.0, 5, lh, (0.0, 600.0)), 0..0);
    assert_eq!(visible_rows(-17.0, 5, lh, (0.0, 600.0)), 1..5);
}

// M11ab Task 6: pointing, typing, chips, choosing.

#[test]
fn card_point_maps_a_panel_pixel_to_its_grid_line() {
    // Row 0 of the region is line -40, at (100, 200); cells 8 x 17.
    let at = |x: f32, y: f32| card_point((x, y), (100.0, 200.0), Line(-40), (8.0, 17.0), 80);
    let (point, side) = at(100.0 + 5.0 * 8.0 + 2.0, 200.0 + 3.0 * 17.0 + 5.0);
    assert_eq!(
        (point.line, point.column, side),
        (Line(-37), Column(5), Side::Left)
    );
    let (point, side) = at(100.0 + 5.0 * 8.0 + 6.0, 200.0);
    assert_eq!(
        (point.line, point.column, side),
        (Line(-40), Column(5), Side::Right)
    );
    // Past the edges: the first and last columns.
    assert_eq!(at(10.0, 200.0).0.column, Column(0));
    assert_eq!(at(10_000.0, 200.0).0.column, Column(79));
}

#[test]
fn typing_snaps_the_column_to_the_bottom() {
    let mut state = CardsState {
        scroll: 340.0,
        max_scroll: 900.0,
        ..CardsState::default()
    };
    state.typed();
    assert_eq!(state.scroll, 0.0);
}

#[test]
fn elapsed_words() {
    let words = running_words("npm test", std::time::Duration::from_secs(75));
    assert_eq!(words, "\u{25cf} npm test \u{b7} 1m 15s");
    assert_eq!(
        running_words("make", std::time::Duration::from_millis(12_400)),
        "\u{25cf} make \u{b7} 12s"
    );
}

#[test]
fn a_chosen_card_is_scrolled_into_view() {
    // A 2000 pt column in a 600 pt view: a card at 400..520 needs the view's top at 400,
    // so the column scrolls up (from its bottom) by 2000 - 600 - 400.
    assert_eq!(reveal(400.0, 120.0, 2000.0, 600.0, 0.0), 1000.0);
    // Already in view (the view shows 1400..2000 at scroll 0): unchanged.
    assert_eq!(reveal(1500.0, 100.0, 2000.0, 600.0, 0.0), 0.0);
    // Taller than the view: its top at the view's top.
    assert_eq!(reveal(100.0, 900.0, 2000.0, 600.0, 0.0), 1300.0);
}

// Final review fixes.

/// #4: scrolled up, new output (a taller column) keeps what you read in place; at the
/// bottom it stays at the bottom.
#[test]
fn scrolled_up_the_view_stays_put_as_the_column_grows() {
    assert_eq!(keep_view(120.0, 1000.0, 1040.0), 160.0);
    assert_eq!(
        keep_view(0.0, 1000.0, 1040.0),
        0.0,
        "at the bottom: stays there"
    );
    assert_eq!(
        keep_view(120.0, 1000.0, 900.0),
        20.0,
        "a shorter column (a clear)"
    );
    assert_eq!(keep_view(120.0, 0.0, 1040.0), 120.0, "no last frame yet");
}

/// #6: Shift+Page Up / Down move the column by a view's height, within its bounds.
#[test]
fn page_keys_scroll_the_column() {
    assert_eq!(page(0.0, 600.0, 2000.0, true), 600.0);
    assert_eq!(page(1800.0, 600.0, 2000.0, true), 2000.0);
    assert_eq!(page(500.0, 600.0, 2000.0, false), 0.0);
}

/// #5: a card's hit areas are cut to the column's view: the part scrolled above it takes no
/// presses (it would lie over the pane's tab bar).
#[test]
fn hits_are_cut_to_the_view() {
    let hit = CardHit {
        id: "c".into(),
        card: (10.0, -50.0, 300.0, 200.0),
        cmd: (10.0, -32.0, 300.0, 17.0),
        fold: Some((21.0, 100.0, 278.0, 17.0)),
        command: None,
        outcome: Outcome::Ok,
    };
    let cut = clip_hit(&hit, (0.0, 0.0, 400.0, 600.0)).expect("partly in view");
    assert_eq!(cut.card, (10.0, 0.0, 300.0, 150.0));
    assert_eq!(
        cut.cmd.3, 0.0,
        "the command line is above the view: no handle"
    );
    assert_eq!(cut.fold, hit.fold, "the fold row is in view");
    assert!(
        clip_hit(&hit, (0.0, 200.0, 400.0, 600.0)).is_none(),
        "wholly out of view"
    );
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

fn cells(text: &str, cols: usize) -> Vec<CellView> {
    let theme = fuxx_ui::theme::Theme::default();
    let mut line: Vec<CellView> = text
        .chars()
        .map(|ch| CellView {
            ch,
            ..CellView::blank(&theme.term_colors())
        })
        .collect();
    line.resize(cols, CellView::blank(&theme.term_colors()));
    line
}

/// The prompt's left part (up to where the typing starts) and its right part (a run at the
/// line's end after two blank cells) are left out; what you typed stays.
#[test]
fn the_prompt_and_its_right_side_are_left_out() {
    let row = format!("{:<34}{}", "~/code/api main ls", "\u{2714} 08:00");
    let line = cells(&row, 40);
    assert_eq!(
        crop(&line, Some(16), Some(18)),
        Crop {
            from: 16,
            cut: Some(34)
        }
    );
    // A plain `$ ` prompt: no right part.
    assert_eq!(
        crop(&cells("$ ls", 40), Some(2), Some(4)),
        Crop { from: 2, cut: None }
    );
    // A double space typed mid-line isn't a right prompt (the run doesn't reach the edge).
    assert_eq!(
        crop(&cells("$ git commit -m  x", 40), Some(2), Some(18)),
        Crop { from: 2, cut: None }
    );
    // Where the typing starts unknown (a reattached session): the whole row.
    assert_eq!(
        crop(&line, None, Some(18)),
        Crop {
            from: 0,
            cut: Some(34)
        }
    );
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

/// #1: a prompt on the screen's last row, then lines printed under it and the cursor moved
/// back up (a completion list): the box still starts at the typing, with its column.
#[test]
fn the_crop_survives_a_scroll() {
    let mut sh = Sh::new(100);
    sh.command("ls", "a\r\nb\r\nc\r\n").prompt();
    sh.feed(b"x\r\n\r\n\r\n\x1b[3A\x1b[3C");
    let items = items_for(&sh.term, &mut SegmentCache::default(), key(2, 0), 0);
    let Some(Item::Live { typing, top, .. }) = items.last() else {
        panic!("a live box")
    };
    assert_eq!(*typing, Some(2), "the typing's column, where B was");
    assert!(
        tag_id_at(&sh.term, *top).is_some(),
        "the box starts on the tag's row"
    );
}

/// Your report (2026-11-21, `cd ../../hube_` then the right prompt in the box): zsh keeps the
/// right prompt until one blank is left before it, where the two-blank rule no longer finds
/// it. Seen once for this prompt, it stays cut while the cursor is left of it and its cells
/// are still exactly what was seen; typed over or dropped, nothing is cut.
#[test]
fn the_right_side_once_seen_stays_cut() {
    let before = cells(&format!("{:<21}{}", "$ cd a", "R 14:40"), 29);
    let first = crop(&before, Some(2), Some(6));
    assert_eq!(first.cut, Some(21), "found with two blanks");
    let seen = seen_right_side(&before, first.cut).expect("remembered");
    // One blank left: the two-blank rule misses it, the memory doesn't.
    let close = cells(&format!("{:<21}{}", "$ cd abcdefghijklmno", "R 14:40"), 29);
    assert_eq!(crop(&close, Some(2), Some(20)).cut, None);
    assert_eq!(remembered_cut(&close, Some(20), &seen), Some(21));
    // The cursor at or past it, or its cells changed (typed over, zsh dropped it): no cut.
    assert_eq!(remembered_cut(&close, Some(21), &seen), None);
    assert_eq!(remembered_cut(&close, None, &seen), None);
    let over = cells("$ cd abcdefghijklmnopqrstuvwx", 29);
    assert_eq!(remembered_cut(&over, Some(28), &seen), None);
    let dropped = cells("$ cd abcdefghijklmno", 29);
    assert_eq!(remembered_cut(&dropped, Some(20), &seen), None);
}

/// #3: nothing you typed is cut: no cut at or left of the cursor, none when the cursor has
/// moved past the row (the typing wraps on).
#[test]
fn typed_text_is_never_cut() {
    let row = format!("{:<34}{}", "$ git commit -m a  b", "\u{2714} 08:00");
    let line = cells(&row, 40);
    assert_eq!(
        crop(&line, Some(2), Some(20)).cut,
        Some(34),
        "a right prompt"
    );
    assert_eq!(
        crop(&line, Some(2), Some(36)).cut,
        None,
        "the cursor is past it"
    );
    assert_eq!(
        crop(&line, Some(2), None).cut,
        None,
        "the typing wrapped on"
    );
}
