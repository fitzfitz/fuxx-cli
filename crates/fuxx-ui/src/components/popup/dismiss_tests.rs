use gpui::{Bounds, MouseButton, point, px, size};

use super::*;

#[test]
fn dismiss_backdrop_left_only() {
    assert_eq!(
        on_press(Buttons::Left, false, MouseButton::Left),
        Press::Close
    );
    assert_eq!(
        on_press(Buttons::Left, false, MouseButton::Right),
        Press::Ignore
    );
    assert_eq!(
        on_press(Buttons::LeftAndRight, false, MouseButton::Right),
        Press::Close
    );
}

/// A right press elsewhere closes the menu and is sent again to what is under it.
#[test]
fn dismiss_right_press_is_resent() {
    assert_eq!(
        on_press(Buttons::LeftAndRight, true, MouseButton::Right),
        Press::CloseAndResend
    );
    assert_eq!(
        on_press(Buttons::LeftAndRight, true, MouseButton::Left),
        Press::Close
    );
}

#[test]
fn dismiss_press_inside_an_exception_stays_open() {
    let chip = Bounds::new(point(px(10.0), px(10.0)), size(px(40.0), px(20.0)));
    assert!(!outside(point(px(20.0), px(20.0)), &[Some(chip)]));
    assert!(outside(point(px(200.0), px(20.0)), &[Some(chip), None]));
}

#[test]
fn dismiss_busy_ignores_presses() {
    assert_eq!(closes_unless_busy(true, Press::Close), Press::Ignore);
    assert_eq!(closes_unless_busy(false, Press::Close), Press::Close);
}

/// The press that closed a popup from outside, on the button that opens it, doesn't open it again.
#[test]
fn closed_at_suppresses_the_reopening_click() {
    let mut closed = ClosedAt::default();
    let at = point(px(5.0), px(5.0));
    closed.stamp(at);
    assert!(closed.just_closed(Some(at)), "the same press");
    assert!(!closed.just_closed(Some(at)), "asked once");
    closed.stamp(at);
    assert!(
        !closed.just_closed(Some(point(px(6.0), px(5.0)))),
        "another press"
    );
    assert!(!closed.just_closed(None), "a key, not a press");
}
