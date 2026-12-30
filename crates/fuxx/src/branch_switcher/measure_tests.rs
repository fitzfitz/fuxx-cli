use super::super::Group;
use super::*;

fn lines() -> Vec<Line> {
    vec![
        Line::Heading(Group::Local),
        Line::Row(1),
        Line::Row(2),
        Line::Heading(Group::Origin),
        Line::Row(3),
    ]
}

#[test]
fn where_each_line_is() {
    let at = Heights::of(&lines());
    assert_eq!(at.tops, [0.0, 36.0, 89.0, 142.0, 178.0]);
    assert_eq!(at.all, 178.0 + 53.0 + 6.0);
    // With no heading over it, the first row keeps off the edge.
    let typed = Heights::of(&[Line::Typed("x".into())]);
    assert_eq!((typed.tops[0], typed.all), (8.0, 67.0));
    assert_eq!(Heights::of(&[]).all, 0.0);
}

#[test]
fn the_lines_in_view() {
    let at = Heights::of(&lines());
    assert_eq!(at.in_view(0.0, 1000.0), 0..=4);
    assert_eq!(at.in_view(0.0, 36.0), 0..=0);
    assert_eq!(at.in_view(0.0, 37.0), 0..=1);
    // The heading and the first row are scrolled away.
    assert_eq!(at.in_view(89.0, 60.0), 2..=3);
}

#[test]
fn a_lit_row_keeps_clear_of_the_fades() {
    let many: Vec<Line> = (0..20).map(Line::Row).collect();
    let at = Heights::of(&many);
    let view = 400.0;
    // In the middle of the view already: nothing moves.
    assert_eq!(at.reveal(3, 0.0, view), 0.0);
    // Down past the end: its foot is over the lower fade.
    let down = at.reveal(8, 0.0, view);
    assert_eq!(at.tops[8] + ROW + BELOW - view, down);
    // Up again: its head is under the upper one.
    assert_eq!(at.reveal(4, 300.0, view), at.tops[4] - ABOVE);
    // The ends are the ends.
    assert_eq!(at.reveal(0, 300.0, view), 0.0);
    assert_eq!(at.reveal(19, 0.0, view), at.all - view);
    // Everything fits.
    assert_eq!(at.reveal(19, 0.0, 5000.0), 0.0);
}

#[test]
fn how_tall_the_list_may_be() {
    assert_eq!(list_most(2000.0), 404.0);
    assert!(list_most(600.0) + OTHERS <= 600.0, "it ends in the window");
    assert_eq!(list_most(200.0), 120.0);
}

#[test]
fn the_first_row_brings_the_list_s_top_with_it() {
    let h = Heights::of(&[Line::Heading(Group::Local), Line::Row(1), Line::Row(2)]);
    assert_eq!(h.reveal(1, 40.0, 60.0), 0.0);
}
