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

/// One wheel event through the chat's note, then box `me`'s handler: whether the box is under the pointer and
/// can move the event's way, and whether the event moves at all.
fn event(
    g: &mut Gesture,
    at: Instant,
    started: bool,
    me: usize,
    over: bool,
    can: bool,
    moving: bool,
) -> Route {
    g.note(started, at, moving);
    g.route(me, over, can, moving)
}

#[test]
fn a_gesture_stays_where_it_started() {
    let t0 = Instant::now();
    let mut g = Gesture::default();
    // Started over box 1, which can move: the box's.
    assert_eq!(event(&mut g, t0, true, 1, true, true, true), Route::Scroll);
    assert_eq!(
        event(&mut g, t0 + ms(16), false, 1, true, true, true),
        Route::Scroll
    );
    // It hits the end mid-gesture, momentum included: stopped, not passed on.
    assert_eq!(
        event(&mut g, t0 + ms(32), false, 1, true, false, true),
        Route::Swallow
    );
    assert_eq!(
        event(&mut g, t0 + ms(200), false, 1, false, false, true),
        Route::Swallow
    );
    // A new touch at the end: the chat's.
    assert_eq!(
        event(&mut g, t0 + ms(250), true, 1, true, false, true),
        Route::Pass
    );
    assert_eq!(
        event(&mut g, t0 + ms(260), false, 1, true, false, true),
        Route::Pass
    );
    // A wheel after a pause (no phases), at the end: the chat's.
    let later = t0 + ms(260) + LATCH_GAP;
    assert_eq!(
        event(&mut g, later, false, 1, true, false, true),
        Route::Pass
    );
    // A new gesture where the box can move: the box's again.
    assert_eq!(
        event(&mut g, t0 + ms(2000), true, 1, true, true, true),
        Route::Scroll
    );
}

/// Review focus 4 and the review's finding 3: a swipe started over the chat stays the chat's when it carries a box
/// under the pointer, even a box that wasn't drawn (so heard nothing) when the swipe began.
#[test]
fn a_gesture_from_the_chat_stays_the_chats() {
    let t0 = Instant::now();
    let mut g = Gesture::default();
    // Over the chat: no box under the pointer (box 1 drawn elsewhere).
    assert_eq!(event(&mut g, t0, true, 1, false, true, true), Route::Pass);
    // Box 2, off screen until now, comes under the pointer mid-swipe.
    assert_eq!(
        event(&mut g, t0 + ms(16), false, 2, true, true, true),
        Route::Pass
    );
    assert_eq!(
        event(&mut g, t0 + ms(32), false, 2, true, true, true),
        Route::Pass
    );
}

/// The review's finding 4: a trackpad touch that doesn't move yet decides nothing; the first move does.
#[test]
fn a_touch_without_movement_decides_nothing() {
    let t0 = Instant::now();
    let mut g = Gesture::default();
    assert_eq!(event(&mut g, t0, true, 1, true, false, false), Route::Pass);
    assert_eq!(
        event(&mut g, t0 + ms(16), false, 1, true, true, true),
        Route::Scroll
    );
}

/// Another box's gesture: a box that doesn't own it lets it by.
#[test]
fn a_box_lets_another_boxs_gesture_by() {
    let t0 = Instant::now();
    let mut g = Gesture::default();
    assert_eq!(event(&mut g, t0, true, 1, true, true, true), Route::Scroll);
    g.note(false, t0 + ms(16), true);
    assert_eq!(g.route(2, true, true, true), Route::Pass);
    assert_eq!(g.route(1, false, true, true), Route::Scroll);
}

#[test]
fn the_key_names_its_row() {
    assert_eq!(unfold_key(UnfoldKind::Turn, 7), "turn:7");
    assert_eq!(unfold_key(UnfoldKind::Done, 7), "done:7");
}

/// An opening stays for `SETTLE_FRAMES` frames drawn after it lands, however late they come (a row's height is
/// measured a frame late, so the chat needs those frames to bring its final height into view); a folding ends when
/// it lands.
#[test]
fn an_opening_stays_a_few_frames_after_it_lands() {
    let t0 = Instant::now();
    let mut open = Unfold::open(t0, None, true);
    assert!(!open.step(t0 + ms(10)), "still opening");
    // Frames long after it landed (a slow machine): it stays for its frames anyway.
    let late = t0 + ms(OPEN_MS * 5);
    for f in 1..SETTLE_FRAMES {
        assert!(!open.step(late), "frame {f} after landing");
    }
    assert!(open.step(late), "gone after its frames");
    let mut instant = Unfold::open(t0, None, false);
    for _ in 1..SETTLE_FRAMES {
        assert!(!instant.step(t0));
    }
    assert!(instant.step(t0));
    let mut fold = Unfold::fold(t0, None, true);
    assert!(!fold.step(t0 + ms(10)));
    assert!(fold.step(t0 + ms(FOLD_MS)));
}

/// The review's finding 5: `/clear` or a rewind forgets the cards from an item on, their open marks and motions with
/// them, so a later card at the same item starts folded.
#[test]
fn forgetting_from_an_item_takes_its_open_marks() {
    let t0 = Instant::now();
    let mut open: std::collections::HashSet<usize> = [3, 7, 9].into();
    let mut moving: std::collections::HashMap<(UnfoldKind, usize), Unfold> = [
        ((UnfoldKind::Done, 7), Unfold::open(t0, None, true)),
        ((UnfoldKind::Turn, 2), Unfold::open(t0, None, true)),
    ]
    .into();
    forget_from(&mut open, &mut moving, 5);
    assert_eq!(open, [3].into());
    assert_eq!(
        moving.keys().copied().collect::<Vec<_>>(),
        [(UnfoldKind::Turn, 2)]
    );
}

/// One way to start a motion for any key (the agent tab's turn boxes and cards, the sidebar's folds): it opens, then
/// turns back from where it got to.
#[test]
fn start_moves_a_key_and_turns_back() {
    let mut map: std::collections::HashMap<&str, Unfold> = std::collections::HashMap::new();
    let t0 = Instant::now();
    start(&mut map, "p", true, t0, true);
    assert!(map["p"].opening());
    let at = t0 + ms(100);
    start(&mut map, "p", false, at, true);
    let u = map["p"];
    assert!(!u.opening());
    let s = u.shown(at);
    assert!(s > 0.0 && s < 1.0, "turned back part-way: {s}");
    // No motion: lands at once.
    start(&mut map, "q", true, t0, false);
    assert!(map["q"].done(t0));
}
