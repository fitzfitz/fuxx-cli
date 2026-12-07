use super::*;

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
                assert!((1.5..=3.5).contains(&f.r), "radius {}", f.r);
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

#[test]
fn drift_grows_then_holds() {
    assert_eq!(drift_height(0.0), 0.0);
    assert_eq!(drift_height(60.0), 28.0);
    assert_eq!(drift_height(600.0), 28.0);
    let mut last = 0.0;
    for s in 0..=60 {
        let h = drift_height(s as f32);
        assert!(h >= last, "{s}s: {h} < {last}");
        last = h;
    }
}

#[test]
fn drift_outline_fits() {
    let (w, h) = (1000.0, 28.0);
    let outline = drift_outline(w, h);
    assert_eq!(outline.first().map(|p| p.0), Some(0.0));
    assert_eq!(outline.last().map(|p| p.0), Some(w));
    for (x, y) in outline {
        assert!((0.6 * h - 0.001..=h + 0.001).contains(&y), "at {x}: {y}");
    }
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

#[test]
fn drift_mounds_stay_clear_of_the_corners() {
    let (w, r) = (1000.0, 11.0);
    let mounds = drift_mounds(w, DRIFT_FULL, r);
    assert!(mounds.len() > 50);
    for m in &mounds {
        assert!(
            m.x - m.r >= r - 0.01 && m.x + m.r <= w - r + 0.01,
            "mound at {} r {}",
            m.x,
            m.r
        );
        assert!(m.top > 0.0 && m.top <= DRIFT_FULL + 0.01, "top {}", m.top);
        assert!(
            m.r >= m.top - 0.01,
            "a mound reaches the bottom: r {} top {}",
            m.r,
            m.top
        );
    }
    assert!(
        drift_mounds(w, 0.0, r).is_empty(),
        "no drift before it grows"
    );
    let middle = mounds.iter().map(|m| m.top).fold(0.0, f32::max);
    assert!(
        middle > 0.6 * DRIFT_FULL,
        "full height away from the ends: {middle}"
    );
}
