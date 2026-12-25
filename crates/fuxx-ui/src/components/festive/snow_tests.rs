use super::*;

/// The snow's date is the local one: 2026-11-30 23:30 UTC is already Dec 1 an hour east, still
/// Nov 30 at UTC and an hour west.
#[test]
fn snow_falls_on_the_local_day() {
    let ms = (fuxx_base::dates::days_from_civil(2026, 11, 30) * 86_400 + 23 * 3600 + 30 * 60)
        as u64
        * 1000;
    assert_eq!(month_day(ms, 3600), (12, 1));
    assert!(in_season(12, 1));
    assert_eq!(month_day(ms, 0), (11, 30));
    assert_eq!(month_day(ms, -3600), (11, 30));
}

#[test]
fn season_edges() {
    assert!(!in_season(11, 30));
    assert!(in_season(12, 1));
    assert!(in_season(12, 31));
    assert!(in_season(1, 1));
    assert!(in_season(1, 6));
    assert!(!in_season(1, 7));
    assert!(!in_season(7, 1));
}

#[test]
fn flakes_are_pure() {
    assert_eq!(flakes(1000.0, 800.0, 12.5), flakes(1000.0, 800.0, 12.5));
}

#[test]
fn flakes_wrap() {
    let (w, h) = (1000.0, 800.0);
    let now = flakes(w, h, 3.0);
    for (i, f) in now.iter().enumerate() {
        let later = flakes(w, h, 3.0 + fall_period(i, h));
        assert!(
            (later[i].y - f.y).abs() < 0.01,
            "flake {i}: {} then {}",
            f.y,
            later[i].y
        );
    }
}

#[test]
fn flakes_stay_in_bounds() {
    for (w, h) in [(300.0, 200.0), (1000.0, 800.0), (2400.0, 1400.0)] {
        for t in [0.0, 7.3, 120.0] {
            for f in flakes(w, h, t) {
                assert!((1.0..=2.2).contains(&f.r), "radius {}", f.r);
                assert!(-f.r <= f.x && f.x <= w + f.r, "x {} in {w}", f.x);
                assert!(-f.r <= f.y && f.y <= h + f.r, "y {} in {h}", f.y);
            }
        }
    }
}

#[test]
fn count_scales() {
    assert_eq!(flake_count(1000.0, 800.0), 60);
    assert_eq!(flake_count(100.0, 100.0), 8);
    assert_eq!(flake_count(10_000.0, 10_000.0), 160);
    assert_eq!(flakes(1000.0, 800.0, 0.0).len(), 60);
}

/// Chore 2026-12-08: the drift fills slowly and evenly, 22 pt in 30 minutes, then holds.
#[test]
fn drift_grows_then_holds() {
    assert_eq!((DRIFT_FULL, DRIFT_GROW_SECS), (22.0, 1800.0));
    assert_eq!(drift_height(0.0), 0.0);
    assert!(
        drift_height(60.0) < 1.0,
        "a minute in it has barely started"
    );
    assert!(
        (drift_height(900.0) - 11.0).abs() < 0.001,
        "halfway at 15 minutes"
    );
    assert_eq!(drift_height(1800.0), 22.0);
    assert_eq!(drift_height(7200.0), 22.0);
    let mut last = 0.0;
    for s in (0..=1800).step_by(10) {
        let h = drift_height(s as f32);
        assert!(h >= last, "{s}s: {h} < {last}");
        last = h;
    }
}

/// Chore 2026-12-08: one drift for every tab, timed from the first time any snow showed (a tab seen
/// for the first time shows the same level, not a fresh one).
#[test]
fn the_drift_starts_once() {
    use std::time::Duration;
    let t0 = std::time::Instant::now();
    let mut start = DriftStart::default();
    assert_eq!(start.secs(t0), 0.0);
    assert!((start.secs(t0 + Duration::from_secs(90)) - 90.0).abs() < 0.001);
    // Asked again later (another tab, after a pause): still from the first time.
    assert!((start.secs(t0 + Duration::from_secs(600)) - 600.0).abs() < 0.001);
}

#[test]
fn light_flakes_show() {
    let (light, dark) = (flake_rgb(false), flake_rgb(true));
    assert_ne!(light, dark);
    let lum = (0.2126 * light.r as f32 + 0.7152 * light.g as f32 + 0.0722 * light.b as f32) / 255.0;
    assert!(lum < 0.85, "light flakes too pale: {lum}");
}

#[test]
fn shots_are_out_of_season() {
    let (m, d) = date_for_shots(None);
    assert_eq!((m, d), (7, 1));
    assert!(!in_season(m, d));
    assert_eq!(date_for_shots(Some((12, 24))), (12, 24));
}

#[test]
fn clock_starts_stopped() {
    let t0 = std::time::Instant::now();
    assert_eq!(
        Clock::new().secs(t0 + std::time::Duration::from_secs(5)),
        0.0
    );
}

#[test]
fn clock_pauses() {
    use std::time::Duration;
    let t0 = std::time::Instant::now();
    let mut clock = Clock::new();
    clock.run(t0);
    clock.stop(t0 + Duration::from_secs(2));
    assert!((clock.secs(t0 + Duration::from_secs(9)) - 2.0).abs() < 0.001);
    clock.run(t0 + Duration::from_secs(10));
    clock.run(t0 + Duration::from_secs(10)); // running again changes nothing
    assert!((clock.secs(t0 + Duration::from_secs(11)) - 3.0).abs() < 0.001);
}

#[test]
fn ticks_only_while_drawn() {
    assert!(keeps_ticking(true, true, true, true));
    assert!(!keeps_ticking(true, true, true, false));
    assert!(!keeps_ticking(false, true, true, true));
    assert!(!keeps_ticking(true, false, true, true));
    assert!(!keeps_ticking(true, true, false, true));
}

#[test]
fn corners_stay_clear() {
    let (w, h, r) = (1000.0, 800.0, 11.0);
    assert!(in_corner(5.0, h - 3.0, w, h, r));
    assert!(in_corner(w - 5.0, h - 3.0, w, h, r));
    assert!(!in_corner(500.0, h - 3.0, w, h, r));
    assert!(!in_corner(5.0, 10.0, w, h, r));
}

/// The bank's height above the bottom at `x`: the highest hump there (0 where none reaches).
fn bank_at(humps: &[Mound], x: f32) -> f32 {
    humps
        .iter()
        .filter(|m| (x - m.x).abs() < m.r)
        .map(|m| m.top - m.r + (m.r * m.r - (x - m.x).powi(2)).sqrt())
        .fold(0.0, f32::max)
}

#[test]
fn drift_rolls_along_the_bottom() {
    let (w, inset) = (1000.0, 11.0);
    let humps = drift(w, DRIFT_FULL, inset);
    assert!((5..=40).contains(&humps.len()), "{} humps", humps.len());
    for m in &humps {
        assert!((60.0..=120.0).contains(&m.r), "a wide hump: r {}", m.r);
        assert!(
            (0.6 * DRIFT_FULL - 0.01..=DRIFT_FULL + 0.01).contains(&m.top),
            "top {}",
            m.top
        );
    }
    let tops = humps.iter().map(|m| m.top);
    let (lo, hi) = (
        tops.clone().fold(f32::MAX, f32::min),
        tops.fold(0.0, f32::max),
    );
    assert!(hi - lo > 1.0, "the top rolls: {lo}..{hi}");
    let first = humps.first().unwrap();
    let last = humps.last().unwrap();
    assert!(
        (first.x - first.r - inset).abs() < 0.01,
        "starts at the left inset"
    );
    assert!(
        (last.x + last.r - (w - inset)).abs() < 0.01,
        "ends at the right inset"
    );
    let mut x = first.x;
    while x <= last.x {
        assert!(
            bank_at(&humps, x) >= 0.4 * DRIFT_FULL,
            "a dip at {x}: {}",
            bank_at(&humps, x)
        );
        x += 1.0;
    }
}

#[test]
fn drift_stays_clear_of_the_corners() {
    for w in [30.0, 60.0, 120.0, 333.0, 1000.0, 2400.0] {
        let inset = 11.0;
        for m in drift(w, DRIFT_FULL, inset) {
            assert!(
                m.x - m.r >= inset - 0.01 && m.x + m.r <= w - inset + 0.01,
                "w {w}: hump at {} r {}",
                m.x,
                m.r
            );
        }
    }
}

#[test]
fn no_drift_before_it_grows() {
    assert!(drift(1000.0, 0.0, 11.0).is_empty());
}

#[test]
fn ticks_at_twenty_frames_a_second() {
    // The user's call (2026-12-08): 30 fps cost 3.8 CPU points against a 3-point limit.
    assert_eq!(TICK_MS, 50);
}

#[test]
fn flipped_reports_each_change_once() {
    let mut was = false;
    assert!(!flipped(&mut was, false), "no change");
    assert!(flipped(&mut was, true), "the season starts / Festive on");
    assert!(was);
    assert!(!flipped(&mut was, true), "reported once");
    assert!(flipped(&mut was, false), "the season ends / Festive off");
    assert!(!was);
}
