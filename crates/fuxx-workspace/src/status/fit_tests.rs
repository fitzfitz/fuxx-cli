//! Tests for the bar's one fit rule.

use super::*;

const GAP: f32 = 10.0;

fn form(width: f32, gives_way: Option<u32>) -> Form {
    Form { width, gives_way }
}

/// On the left a clock (100, then 40 for good); on the right a chip (80, 30, gone) and a pill (60 for good).
fn at(room: f32) -> Vec<usize> {
    let clock = [form(100.0, Some(20)), form(40.0, None)];
    let chip = [form(80.0, Some(10)), form(30.0, Some(30)), form(0.0, None)];
    let pill = [form(60.0, None)];
    fit(
        &[
            (Side::Left, &clock),
            (Side::Right, &chip),
            (Side::Right, &pill),
        ],
        GAP,
        room,
    )
}

#[test]
fn everything_fits_shows_the_widest() {
    // 100, then 10, then 80 + 10 + 60.
    assert_eq!(at(260.0), [0, 0, 0]);
    assert_eq!(at(5000.0), [0, 0, 0]);
    assert!(fit(&[], GAP, 0.0).is_empty());
}

#[test]
fn the_lowest_number_gives_way_first() {
    // The chip to 30, then the clock to 40, then the chip altogether: one at a time, only as far as it takes.
    assert_eq!(at(259.0), [0, 1, 0]);
    assert_eq!(at(210.0), [0, 1, 0]);
    assert_eq!(at(209.0), [1, 1, 0]);
    assert_eq!(at(150.0), [1, 1, 0]);
    assert_eq!(at(149.0), [1, 2, 0]);
}

#[test]
fn a_form_without_a_number_never_goes() {
    // Nothing left to give way: the clock's short form and the pill stay, room or not.
    assert_eq!(at(0.0), [1, 2, 0]);
    // A last form with a number has nothing to give way to: it stays, and holds nobody else up.
    let last = [form(50.0, Some(1))];
    let next = [form(50.0, Some(2)), form(20.0, None)];
    let got = fit(&[(Side::Left, &last), (Side::Left, &next)], GAP, 0.0);
    assert_eq!(got, [0, 1]);
}

#[test]
fn a_hidden_form_takes_no_gap() {
    let pill = [form(60.0, Some(1)), form(20.0, None)];
    let gone = [form(0.0, None)];
    let pieces: [(Side, &[Form]); 3] = [
        (Side::Left, &gone),
        (Side::Right, &gone),
        (Side::Right, &pill),
    ];
    // Alone in the bar: exactly its own width, no gap to either side.
    assert_eq!(fit(&pieces, GAP, 60.0), [0, 0, 0]);
    assert_eq!(fit(&pieces, GAP, 59.0), [0, 0, 1]);
}
