use super::*;

fn focused(at: Instant) -> CaretBlink {
    CaretBlink {
        focused: true,
        ..CaretBlink::new(at)
    }
}

#[test]
fn solid_while_typing() {
    let t0 = Instant::now();
    let b = focused(t0);
    assert!(b.shown(t0));
    assert!(b.shown(t0 + Duration::from_millis(499)));
}

#[test]
fn flips_every_half_second() {
    let t0 = Instant::now();
    let b = focused(t0);
    assert!(!b.shown(t0 + Duration::from_millis(600)));
    assert!(b.shown(t0 + Duration::from_millis(1100)));
    assert!(!b.shown(t0 + Duration::from_millis(1600)));
    assert_eq!(
        b.next_flip(t0 + Duration::from_millis(600)),
        Some(Duration::from_millis(400))
    );
}

#[test]
fn stops_after_twenty_idle_seconds() {
    let t0 = Instant::now();
    let b = focused(t0);
    let late = t0 + IDLE_STOP + Duration::from_millis(700);
    assert!(b.shown(late), "solid once idle");
    assert_eq!(b.next_flip(late), None);
    // The last flip lands on the stop, not past it.
    let near = t0 + IDLE_STOP - Duration::from_millis(100);
    assert_eq!(b.next_flip(near), Some(Duration::from_millis(100)));
}

#[test]
fn unfocused_has_no_caret_and_no_timer() {
    let t0 = Instant::now();
    let b = CaretBlink::new(t0);
    assert!(!b.shown(t0));
    assert_eq!(b.next_flip(t0), None);
}

#[test]
fn off_or_in_the_background_is_solid() {
    let t0 = Instant::now();
    let later = t0 + Duration::from_millis(600);
    for b in [
        CaretBlink {
            enabled: false,
            ..focused(t0)
        },
        CaretBlink {
            window_active: false,
            ..focused(t0)
        },
    ] {
        assert!(b.shown(later));
        assert_eq!(b.next_flip(later), None);
    }
}

/// Chore 28: a field's blink as it renders: a new `seen` (its text, caret or focus) makes it
/// solid and asks for one timer; no second timer while one waits; the timer's end asks for
/// the next.
#[test]
fn a_blinker_asks_for_one_timer_at_a_time() {
    let t0 = Instant::now();
    let mut b = Blinker::new(t0);
    assert_eq!(b.update(1, true, true, true, t0), Some(FLIP));
    assert!(b.on());
    assert_eq!(b.update(1, true, true, true, t0), None, "one waits");
    b.timer_done();
    let t1 = t0 + Duration::from_millis(600);
    assert_eq!(
        b.update(1, true, true, true, t1),
        Some(Duration::from_millis(400))
    );
    assert!(!b.on(), "off in its second half-second");
    // Typing: solid again, a fresh timer.
    let t2 = t0 + Duration::from_millis(700);
    assert_eq!(b.update(2, true, true, true, t2), Some(FLIP));
    assert!(b.on());
    // Unfocused: no caret, no timer.
    let mut b = Blinker::new(t0);
    assert_eq!(b.update(1, false, true, true, t0), None);
    assert!(!b.on());
}
