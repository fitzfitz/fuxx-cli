use gpui::{bounds, point, px, size};

use super::*;

const PAGE: NSSize = NSSize::new(400.0, 300.0);

fn area(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Area {
    Area {
        bounds: bounds(point(px(x), px(y)), size(px(w), px(h))),
        gives: Gives::All { radius: px(radius) },
    }
}

fn presses(a: Area) -> Area {
    Area {
        gives: Gives::Presses,
        ..a
    }
}

fn drawn(kept: &[NSRect], x: f64, y: f64) -> usize {
    let holds = |r: &&NSRect| {
        (r.origin.x..r.origin.x + r.size.width).contains(&x)
            && (r.origin.y..r.origin.y + r.size.height).contains(&y)
    };
    kept.iter().filter(holds).count()
}

fn surface(kept: &[NSRect]) -> f64 {
    kept.iter().map(|r| r.size.width * r.size.height).sum()
}

#[test]
fn areas_are_counted_from_the_page_and_those_elsewhere_left_out() {
    let page = bounds(point(px(100.0), px(50.0)), size(px(400.0), px(300.0)));
    let near = area(90.0, 40.0, 20.0, 20.0, 5.0);
    let beside = area(10.0, 40.0, 50.0, 50.0, 5.0);
    let gaps = over(page, &[beside, near]);
    assert_eq!(gaps, [area(-10.0, -10.0, 20.0, 20.0, 5.0)]);
    assert!(in_gap(&gaps, point(px(5.0), px(5.0)), false));
    assert!(!in_gap(&gaps, point(px(15.0), px(5.0)), false));
}

#[test]
fn a_page_with_nothing_drawn_over_it_isnt_cut() {
    assert_eq!(kept(PAGE, &[]), None);
    let strip = presses(area(0.0, 0.0, 6.0, 300.0, 0.0));
    assert_eq!(kept(PAGE, &[strip]), None, "a strip takes only presses");
    let on_it = point(px(3.0), px(100.0));
    assert!(in_gap(&[strip], on_it, false));
    assert!(
        !in_gap(&[strip], on_it, true),
        "the page still scrolls under it"
    );
    let popup = area(0.0, 0.0, 50.0, 300.0, 8.0);
    assert!(in_gap(&[popup], on_it, true), "a popup scrolls itself");
}

#[test]
fn a_square_hole_leaves_the_page_round_it() {
    let left = kept(PAGE, &[area(50.0, 20.0, 100.0, 40.0, 0.0)]).unwrap();
    assert_eq!(surface(&left), 400.0 * 300.0 - 100.0 * 40.0);
    assert_eq!(drawn(&left, 100.0, 40.0), 0);
    for (x, y) in [(100.0, 10.0), (100.0, 70.0), (40.0, 40.0), (160.0, 40.0)] {
        assert_eq!(drawn(&left, x, y), 1, "{x} {y}");
    }
}

#[test]
fn where_two_holes_meet_the_page_stays_out() {
    let (a, b) = (
        area(50.0, 20.0, 100.0, 40.0, 0.0),
        area(120.0, 40.0, 100.0, 40.0, 0.0),
    );
    let left = kept(PAGE, &[a, b]).unwrap();
    assert_eq!(drawn(&left, 130.0, 50.0), 0, "in both");
    assert_eq!(surface(&left), 400.0 * 300.0 - (8000.0 - 30.0 * 20.0));
    let inside = area(60.0, 25.0, 20.0, 10.0, 0.0);
    assert_eq!(surface(&kept(PAGE, &[a, inside]).unwrap()), 116_000.0);
}

#[test]
fn a_rounded_holes_corners_are_the_pages() {
    let left = kept(PAGE, &[area(50.0, 20.0, 100.0, 40.0, 10.0)]).unwrap();
    assert_eq!(drawn(&left, 51.0, 21.0), 1, "outside the curve");
    assert_eq!(drawn(&left, 54.0, 24.0), 0, "inside it");
    assert_eq!(drawn(&left, 100.0, 20.2), 0, "its straight edge");
    let corners = (4.0 - std::f64::consts::PI) * 100.0;
    let off = surface(&left) - (400.0 * 300.0 - 4000.0 + corners);
    assert!(off.abs() < 2.0, "{off}");
}

#[test]
fn a_hole_may_hang_over_the_pages_edges_or_hide_it_all() {
    let left = kept(PAGE, &[area(-20.0, 280.0, 60.0, 50.0, 8.0)]).unwrap();
    assert!(left.iter().all(|r| r.origin.x >= 0.0
        && r.origin.y >= 0.0
        && r.origin.x + r.size.width <= 400.0
        && r.origin.y + r.size.height <= 300.0));
    assert_eq!(drawn(&left, 10.0, 295.0), 0);
    assert_eq!(
        kept(PAGE, &[area(-20.0, -20.0, 500.0, 400.0, 8.0)]),
        Some(vec![])
    );
}
