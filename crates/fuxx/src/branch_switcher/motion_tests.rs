use std::time::{Duration, Instant};

use super::*;

fn after(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

#[test]
fn a_taller_change_takes_longer() {
    assert_eq!(height_ms(300.0, 300.0), 150);
    assert_eq!(height_ms(300.0, 200.0), height_ms(200.0, 300.0));
    let (short, tall) = (height_ms(0.0, 100.0), height_ms(0.0, 600.0));
    assert!(150 < short && short < tall, "{short} {tall}");
    assert_eq!(tall, 220);
    assert_eq!(height_ms(0.0, 5000.0), 220);
}

#[test]
fn it_gets_there_and_stops() {
    let start = Instant::now();
    let mut light = Glide::default();
    light.put(10.0);
    assert!(!light.moving(start));
    light.aim(110.0, GLIDE, false, start);
    assert_eq!(light.at(start), 10.0);
    let half = light.at(after(start, GLIDE / 2));
    assert!(60.0 < half && half < 110.0, "fast, then settling: {half}");
    assert!(light.moving(after(start, GLIDE - 1)));
    assert_eq!(light.at(after(start, GLIDE)), 110.0);
    assert!(!light.moving(after(start, GLIDE)));
}

#[test]
fn a_new_target_starts_where_the_light_is() {
    let start = Instant::now();
    let mut light = Glide::default();
    light.aim(100.0, GLIDE, false, start);
    let turn = after(start, 40);
    let was = light.at(turn);
    assert!(0.0 < was && was < 100.0);
    light.aim(0.0, GLIDE, false, turn);
    assert_eq!(light.at(turn), was);
    // The same target again doesn't begin anew.
    light.aim(0.0, GLIDE, false, after(turn, 100));
    assert_eq!(light.at(after(turn, GLIDE)), 0.0);
}

#[test]
fn no_motion_when_it_is_off() {
    let start = Instant::now();
    let mut light = Glide::default();
    light.aim(100.0, GLIDE, true, start);
    assert_eq!(light.at(start), 100.0);
    assert!(!light.moving(start));
    // Switched off half way: it is there.
    light.aim(200.0, GLIDE, false, start);
    light.aim(200.0, GLIDE, true, after(start, 10));
    assert_eq!(light.at(after(start, 10)), 200.0);
}
