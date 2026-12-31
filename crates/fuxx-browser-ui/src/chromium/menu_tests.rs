//! The keys in a page's open list.

use fuxx_browser::cdp::hands::Choice;
use fuxx_browser::pick::PageRect;

use super::*;

/// `A1`, `A2` (off) and `A3` in group A, then `Beta`, which is chosen, and `Bravo`.
fn menu() -> Menu {
    let option = |label: &str, group: Option<&str>, on| Choice {
        label: label.into(),
        group: group.map(Into::into),
        on,
    };
    let at = PageRect {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 20.0,
    };
    Menu::new(Choices {
        at,
        options: vec![
            option("A1", Some("A"), true),
            option("A2", Some("A"), false),
            option("A3", Some("A"), true),
            option("Beta", None, true),
            option("Bravo", None, true),
        ],
        chosen: Some(3),
        world: 1,
    })
}

#[test]
fn the_keys_walk_what_can_be_chosen() {
    let mut menu = menu();
    assert_eq!(menu.lit, Some(3), "it opens on the one chosen");
    assert_eq!((menu.key("up", None), menu.lit), (Key::Moved, Some(2)));
    assert_eq!((menu.key("up", None), menu.lit), (Key::Moved, Some(0)));
    assert_eq!((menu.key("up", None), menu.lit), (Key::Kept, Some(0)));
    assert_eq!((menu.key("end", None), menu.lit), (Key::Moved, Some(4)));
    assert_eq!(menu.key("enter", None), Key::Chosen(4));
    assert_eq!(menu.key("escape", None), Key::Closed);
}

#[test]
fn a_letter_goes_to_the_next_that_starts_with_it() {
    let mut menu = menu();
    assert_eq!(menu.key("b", Some("b")), Key::Moved);
    assert_eq!(menu.lit, Some(4));
    menu.key("b", Some("b"));
    assert_eq!(menu.lit, Some(3), "round again");
    menu.key("a", Some("a"));
    assert_eq!(menu.lit, Some(0));
    assert_eq!(menu.key("x", Some("x")), Key::Kept);
}

#[test]
fn a_group_has_a_row_of_its_own() {
    let menu = menu();
    assert_eq!([0, 2, 3].map(|i| menu.row_of(i)), [1, 3, 4]);
}
