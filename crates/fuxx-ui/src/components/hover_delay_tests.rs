use super::*;

#[test]
fn opens_after_a_rest() {
    let mut h = HoverDelay::default();
    let t = h.enter(Part::Anchor).expect("a wait");
    assert!(!h.is_open());
    assert!(h.settle(t));
    assert!(h.is_open());
}

#[test]
fn leaving_before_the_delay_opens_nothing() {
    let mut h = HoverDelay::default();
    let t = h.enter(Part::Anchor).unwrap();
    assert_eq!(h.leave(Part::Anchor), None);
    assert!(!h.settle(t));
    assert!(!h.is_open());
}

#[test]
fn coming_back_restarts_the_wait() {
    let mut h = HoverDelay::default();
    let first = h.enter(Part::Anchor).unwrap();
    h.leave(Part::Anchor);
    let second = h.enter(Part::Anchor).unwrap();
    assert!(!h.settle(first), "the first timer is stale");
    assert!(!h.is_open());
    assert!(h.settle(second));
    assert!(h.is_open());
}

#[test]
fn the_panel_keeps_it_open() {
    let mut h = HoverDelay::default();
    let t = h.enter(Part::Anchor).unwrap();
    h.settle(t);
    let closing = h.leave(Part::Anchor).expect("a grace before closing");
    assert_eq!(h.enter(Part::Panel), None);
    assert!(!h.settle(closing));
    assert!(h.is_open());
    let closing = h.leave(Part::Panel).unwrap();
    assert!(h.settle(closing));
    assert!(!h.is_open());
}

#[test]
fn closed_while_over_waits_for_a_fresh_arrival() {
    let mut h = HoverDelay::default();
    let t = h.enter(Part::Anchor).unwrap();
    h.settle(t);
    h.close();
    assert!(!h.is_open());
    assert_eq!(h.leave(Part::Anchor), None, "already closed");
    let t = h.enter(Part::Anchor).expect("a fresh wait");
    assert!(h.settle(t));
}

/// The status bar's strip opens on a press too (the review's finding 13: one hover rule).
#[test]
fn a_press_opens_at_once() {
    let mut h = HoverDelay::default();
    let t = h.enter(Part::Anchor).unwrap();
    h.open_now();
    assert!(h.is_open());
    assert!(!h.settle(t), "the rest's timer is moot");
    assert!(h.is_open());
    let closing = h
        .leave(Part::Anchor)
        .expect("leaving closes it after the grace");
    assert!(h.settle(closing));
    assert!(!h.is_open());
}

#[test]
fn close_drops_a_pending_open() {
    let mut h = HoverDelay::default();
    let t = h.enter(Part::Anchor).unwrap();
    h.close();
    assert!(!h.settle(t));
    assert!(!h.is_open());
}
