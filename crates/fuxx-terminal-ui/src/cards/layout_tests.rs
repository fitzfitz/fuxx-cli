use fuxx_term::blocks::Outcome;
use fuxx_ui::components::folder_tab::{PILL_GAP, PILL_H, PILL_MAX};

use super::super::Header;
use super::*;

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
