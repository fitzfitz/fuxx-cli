use super::*;
use gpui::px;

fn k(row: usize, piece: usize) -> Key {
    Key { row, piece }
}
fn at(row: usize, piece: usize, ix: usize) -> Pos {
    Pos {
        key: k(row, piece),
        ix,
    }
}
fn b(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
}

#[test]
fn a_selection_reads_in_order_whichever_way_it_was_dragged() {
    let down = Sel::new(at(1, 0, 4), at(3, 2, 1));
    let up = Sel::new(at(3, 2, 1), at(1, 0, 4));
    assert_eq!(down.ordered(), (at(1, 0, 4), at(3, 2, 1)));
    assert_eq!(up.ordered(), down.ordered());
    assert!(Sel::new(at(2, 0, 3), at(2, 0, 3)).is_empty());
    assert!(!down.is_empty());
}

#[test]
fn each_piece_gets_its_part_of_the_selection() {
    let sel = Sel::new(at(2, 1, 6), at(4, 0, 3));
    assert_eq!(sel.range_in(k(2, 0), 20), None, "before it");
    assert_eq!(
        sel.range_in(k(2, 1), 20),
        Some(6..20),
        "its first piece, from the anchor"
    );
    assert_eq!(
        sel.range_in(k(3, 5), 9),
        Some(0..9),
        "a piece between, whole"
    );
    assert_eq!(
        sel.range_in(k(4, 0), 20),
        Some(0..3),
        "its last piece, to the head"
    );
    assert_eq!(sel.range_in(k(4, 1), 20), None, "after it");
    // Within one piece, dragged backwards; an index past a shorter text is held to it.
    let back = Sel::new(at(5, 0, 30), at(5, 0, 2));
    assert_eq!(back.range_in(k(5, 0), 10), Some(2..10));
    assert_eq!(
        Sel::new(at(5, 0, 2), at(5, 0, 2)).range_in(k(5, 0), 10),
        None
    );
}

#[test]
fn the_copied_text_keeps_lines_and_paragraphs() {
    let pieces = [
        (k(0, 0), "Explain the fix"),
        (k(1, 0), "What changed"),
        (k(1, 1), "The test expects past dates."),
        (k(1, 2), "Parse dates first"),
        (k(2, 0), "Thanks"),
    ];
    let sel = Sel::new(at(0, 0, 8), at(1, 2, 5));
    assert_eq!(
        selected_text(&sel, &pieces),
        "the fix\n\nWhat changed\nThe test expects past dates.\nParse"
    );
    let one = Sel::new(at(1, 1, 9), at(1, 1, 4));
    assert_eq!(selected_text(&one, &pieces), "test ");
}

#[test]
fn a_double_click_takes_the_word() {
    let t = "call is_past_date(now), then 42.";
    assert_eq!(&t[word_at(t, 7)], "is_past_date");
    assert_eq!(&t[word_at(t, 0)], "call");
    assert_eq!(&t[word_at(t, 30)], "42");
    assert_eq!(&t[word_at(t, 17)], "(", "punctuation alone");
    assert_eq!(word_at("", 0), 0..0);
    // Past the end, or inside a multi-byte letter, still a word.
    assert_eq!(&t[word_at(t, 99)], ".");
    let u = "café au lait";
    assert_eq!(&u[word_at(u, 4)], "café");
}

#[test]
fn a_press_hits_only_text_a_drag_reaches_the_nearest() {
    let boxes = [
        (k(0, 0), b(100.0, 10.0, 300.0, 20.0)),
        (k(1, 0), b(20.0, 60.0, 500.0, 40.0)),
        (k(1, 1), b(20.0, 110.0, 200.0, 20.0)),
    ];
    assert_eq!(hit(&boxes, point(px(150.0), px(20.0))), Some(0));
    assert_eq!(hit(&boxes, point(px(30.0), px(120.0))), Some(2));
    assert_eq!(
        hit(&boxes, point(px(50.0), px(20.0))),
        None,
        "left of a bubble"
    );
    assert_eq!(
        hit(&boxes, point(px(300.0), px(45.0))),
        None,
        "between rows"
    );
    // A drag: across on its line, else the nearest row above or below.
    assert_eq!(nearest(&boxes, point(px(50.0), px(20.0))), Some(0));
    assert_eq!(nearest(&boxes, point(px(600.0), px(120.0))), Some(2));
    assert_eq!(
        nearest(&boxes, point(px(300.0), px(52.0))),
        Some(1),
        "just above row 1"
    );
    assert_eq!(
        nearest(&boxes, point(px(300.0), px(-40.0))),
        Some(0),
        "above it all"
    );
    assert_eq!(
        nearest(&boxes, point(px(300.0), px(900.0))),
        Some(2),
        "below it all"
    );
    assert_eq!(nearest(&[], point(px(0.0), px(0.0))), None);
}

#[test]
fn link_at_finds_the_link_under_a_place() {
    let mut links: BTreeMap<Key, Links> = BTreeMap::new();
    links.insert(
        k(2, 1),
        Rc::new(vec![
            (4..12, "https://a.dev/docs".to_string()),
            (20..25, "src/main.rs".to_string()),
        ]),
    );
    assert_eq!(link_at(&links, at(2, 1, 4)), Some("https://a.dev/docs"));
    assert_eq!(link_at(&links, at(2, 1, 11)), Some("https://a.dev/docs"));
    assert_eq!(link_at(&links, at(2, 1, 12)), None, "just past it");
    assert_eq!(link_at(&links, at(2, 1, 22)), Some("src/main.rs"));
    assert_eq!(link_at(&links, at(2, 0, 5)), None, "another piece");
    assert_eq!(link_at(&links, at(3, 1, 5)), None, "a piece with no links");
}

#[test]
fn the_wash_covers_the_selected_lines() {
    let piece = b(10.0, 100.0, 400.0, 60.0);
    let line = px(20.0);
    // One line.
    assert_eq!(
        wash(
            point(px(50.0), px(100.0)),
            point(px(90.0), px(100.0)),
            line,
            piece
        ),
        vec![b(50.0, 100.0, 40.0, 20.0)]
    );
    // Three lines: the first to the right edge, the middle whole, the last from the left.
    assert_eq!(
        wash(
            point(px(50.0), px(100.0)),
            point(px(70.0), px(140.0)),
            line,
            piece
        ),
        vec![
            b(50.0, 100.0, 360.0, 20.0),
            b(10.0, 120.0, 400.0, 20.0),
            b(10.0, 140.0, 60.0, 20.0),
        ]
    );
}
