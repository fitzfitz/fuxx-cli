use super::*;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn opens_eased_and_lands_on_one() {
    let t0 = Instant::now();
    let u = Unfold::open(t0, None, true);
    assert!(u.opening());
    assert_eq!(u.shown(t0), 0.0);
    let mut last = 0.0;
    for n in 1..OPEN_MS {
        let s = u.shown(t0 + ms(n));
        assert!(s >= last && s < 1.0, "{n} ms: {s}");
        last = s;
    }
    assert!(!u.done(t0 + ms(OPEN_MS - 1)));
    assert_eq!(u.shown(t0 + ms(OPEN_MS)), 1.0);
    assert_eq!(u.shown(t0 + ms(OPEN_MS * 10)), 1.0);
    assert!(u.done(t0 + ms(OPEN_MS)));
}

/// Review focus 1: a fold mid-open turns back from where it is.
#[test]
fn folds_back_from_where_it_was() {
    let t0 = Instant::now();
    let open = Unfold::open(t0, None, true);
    let at = t0 + ms(100);
    let half = open.shown(at);
    assert!(half > 0.0 && half < 1.0);
    let fold = Unfold::fold(at, Some(&open), true);
    assert!(!fold.opening());
    assert!((fold.shown(at) - half).abs() < 1e-6);
    assert_eq!(fold.shown(at + ms(FOLD_MS)), 0.0);
    assert!(fold.done(at + ms(FOLD_MS)));
    // And back open again from there.
    let mid = at + ms(50);
    let again = Unfold::open(mid, Some(&fold), true);
    assert!((again.shown(mid) - fold.shown(mid)).abs() < 1e-6);
}

#[test]
fn no_motion_is_instant() {
    let now = Instant::now();
    let open = Unfold::open(now, None, false);
    assert_eq!(open.shown(now), 1.0);
    assert!(open.done(now));
    let fold = Unfold::fold(now, Some(&open), false);
    assert_eq!(fold.shown(now), 0.0);
    assert!(fold.done(now));
}

/// Review focus 2: the bottom comes into view, the top never leaves it.
#[test]
fn reveal_shows_the_bottom_but_keeps_the_top() {
    let view = (0.0, 600.0);
    assert_eq!(reveal_by(view, (500.0, 700.0)), 100.0);
    assert_eq!(reveal_by(view, (100.0, 900.0)), 100.0);
    assert_eq!(reveal_by(view, (100.0, 500.0)), 0.0);
    assert_eq!(reveal_by(view, (-50.0, 700.0)), 0.0);
}

#[test]
fn a_gesture_stays_where_it_started() {
    let t0 = Instant::now();
    let mut l = Latch::default();
    // Started over the box, which can move: the box's.
    assert_eq!(l.route(true, true, t0, true), Route::Scroll);
    assert_eq!(l.route(true, false, t0 + ms(16), true), Route::Scroll);
    // It hits the end mid-gesture, momentum included: stopped, not passed on.
    assert_eq!(l.route(true, false, t0 + ms(32), false), Route::Swallow);
    assert_eq!(l.route(false, false, t0 + ms(200), false), Route::Swallow);
    // A new touch at the end: the chat's.
    assert_eq!(l.route(true, true, t0 + ms(250), false), Route::Pass);
    assert_eq!(l.route(true, false, t0 + ms(260), false), Route::Pass);
    // A wheel after a pause (no phases), at the end: the chat's.
    assert_eq!(
        l.route(true, false, t0 + ms(260) + LATCH_GAP, false),
        Route::Pass
    );
    // A new gesture where the box can move: the box's again.
    assert_eq!(l.route(true, true, t0 + ms(2000), true), Route::Scroll);
}

/// Review focus 4: a swipe started over the chat stays the chat's when it reaches the box.
#[test]
fn a_gesture_from_the_chat_stays_the_chats() {
    let t0 = Instant::now();
    let mut l = Latch::default();
    assert_eq!(l.route(false, true, t0, true), Route::Pass);
    assert_eq!(l.route(true, false, t0 + ms(16), true), Route::Pass);
    assert_eq!(l.route(true, false, t0 + ms(32), true), Route::Pass);
}

#[test]
fn the_key_names_its_row() {
    assert_eq!(unfold_key(UnfoldKind::Turn, 7), "turn:7");
    assert_eq!(unfold_key(UnfoldKind::Done, 7), "done:7");
}

/// An opening stays a moment after it lands (`SETTLE`), so the chat can bring its final height into view (a row's
/// height is measured a frame late); a folding ends when it lands.
#[test]
fn an_opening_stays_a_moment_after_it_lands() {
    let t0 = Instant::now();
    let open = Unfold::open(t0, None, true);
    assert!(!open.finished(t0 + ms(OPEN_MS)));
    assert!(open.finished(t0 + ms(OPEN_MS) + SETTLE));
    let instant = Unfold::open(t0, None, false);
    assert!(!instant.finished(t0));
    assert!(instant.finished(t0 + SETTLE));
    let fold = Unfold::fold(t0, None, true);
    assert!(fold.finished(t0 + ms(FOLD_MS)));
}
