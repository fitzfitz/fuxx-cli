use super::*;
use crate::new_tab::model::NewKind;

/// `n` agents (presets 0, 1, 2…).
fn agents(n: usize) -> Vec<usize> {
    (0..n).collect()
}

const LAST: [f32; 3] = [160.0, 190.0, 260.0];

fn at(width: f32, height: f32, agents: &[usize], last: &[f32], lit: Option<&Lit>) -> PageLayout {
    layout(&Input {
        width,
        height,
        agents,
        last,
        lit,
    })
}

fn at_size(width: f32, height: f32) -> PageLayout {
    at(width, height, &agents(5), &LAST, None)
}

fn find<'a>(l: &'a PageLayout, lit: &Lit) -> &'a Spot {
    l.spots.iter().find(|s| s.lit == *lit).expect("a spot")
}

fn right(b: &Bounds<f32>) -> f32 {
    b.origin.x + b.size.width
}

fn foot(b: &Bounds<f32>) -> f32 {
    b.origin.y + b.size.height
}

fn overlap(a: &Bounds<f32>, b: &Bounds<f32>) -> bool {
    let eps = 0.01;
    a.origin.x + eps < right(b)
        && b.origin.x + eps < right(a)
        && a.origin.y + eps < foot(b)
        && b.origin.y + eps < foot(a)
}

/// (column, plate, glyph, plate's corner).
fn icon(l: &PageLayout) -> (f32, f32, f32, f32) {
    let spot = find(l, &Lit::Icon(NewKind::Terminal));
    (
        spot.bounds.size.width,
        spot.plate.size.width,
        l.icon,
        l.corner,
    )
}

/// How many things to go on with show.
fn lasts(l: &PageLayout) -> usize {
    let last = l.spots.iter().filter(|s| matches!(s.lit, Lit::Last(_)));
    last.count()
}

#[test]
fn what_goes_at_each_size() {
    let wide = at_size(1100.0, 760.0);
    assert_eq!(icon(&wide), (64.0, 52.0, 22.0, 16.0));
    assert_eq!((wide.sign, wide.names, lasts(&wide)), (true, true, 3));
    assert_eq!(
        (wide.field.size.width, wide.field.size.height),
        (540.0, 52.0)
    );
    assert_eq!(wide.field_corner, 17.0);
    let last = find(&wide, &Lit::Last(2)).bounds.size;
    assert_eq!((last.width, last.height), (220.0, 50.0), "at most 220 wide");
    // Widths: each limit, and one point over it.
    assert_eq!(icon(&at_size(661.0, 760.0)).0, 64.0);
    assert_eq!(icon(&at_size(660.0, 760.0)), (56.0, 46.0, 20.0, 14.0));
    let row = at_size(501.0, 760.0);
    let y = |l: &PageLayout, i| find(l, &Lit::Last(i)).bounds.origin.y;
    assert_eq!((lasts(&row), y(&row, 0)), (3, y(&row, 1)));
    let stack = at_size(500.0, 760.0);
    assert_eq!((lasts(&stack), y(&stack, 0) + 44.0), (2, y(&stack, 1)));
    assert_eq!(find(&stack, &Lit::Last(0)).bounds.size.width, 300.0);
    assert_eq!(lasts(&at_size(500.0, 621.0)), 2);
    assert_eq!(lasts(&at_size(500.0, 620.0)), 0);
    assert_eq!(lasts(&at_size(501.0, 620.0)), 3);
    assert!(at_size(361.0, 760.0).names);
    let narrow = at_size(360.0, 760.0);
    assert_eq!(icon(&narrow), (42.0, 40.0, 19.0, 12.0));
    assert_eq!((narrow.names, narrow.field.size.height), (false, 44.0));
    assert_eq!(narrow.field_corner, 14.0);
    assert_eq!(narrow.field.origin.x, 14.0);
    // Heights.
    assert!(at_size(1100.0, 541.0).sign);
    assert!(!at_size(1100.0, 540.0).sign);
    assert_eq!(lasts(&at_size(1100.0, 431.0)), 3);
    assert_eq!(lasts(&at_size(1100.0, 430.0)), 0);
    assert_eq!(icon(&at_size(1100.0, 311.0)).0, 64.0);
    let short = at_size(1100.0, 310.0);
    assert_eq!(icon(&short), (40.0, 38.0, 18.0, 12.0));
    assert_eq!((short.names, short.field.size.height), (false, 42.0));
    assert_eq!(at_size(1100.0, 261.0).words.size.height, 24.0);
    let low = at_size(1100.0, 260.0);
    assert_eq!(low.words.size.height, 0.0);
    assert!(low.divider.is_none(), "one group");
}

#[test]
fn a_third_of_the_way_down() {
    for (w, h) in [(1100.0, 760.0), (660.0, 700.0), (1100.0, 520.0)] {
        let l = at_size(w, h);
        let top = l.field.origin.y - if l.sign { 54.0 } else { 0.0 };
        let under = h - l.bottom;
        assert!((under - 2.0 * top).abs() < 0.1, "{w} × {h}: {top} {under}");
    }
    let short = at_size(1100.0, 300.0);
    assert!((short.field.origin.y - (300.0 - short.bottom)).abs() < 0.1);
}

/// Every size of the grid.
fn grid() -> impl Iterator<Item = (f32, f32)> {
    (220..=1600)
        .step_by(20)
        .flat_map(|w| (200..=1000).step_by(20).map(move |h| (w as f32, h as f32)))
}

#[test]
fn nothing_leaves_the_pane() {
    for (w, h) in grid() {
        for n in [0, 5, 12] {
            let l = at(w, h, &agents(n), &LAST, None);
            let said = format!("{w} × {h}, {n} agents");
            assert!(
                l.field.origin.x >= 13.9 && right(&l.field) <= w - 13.9,
                "{said}"
            );
            let shown: Vec<&Spot> = l.spots.iter().filter(|s| s.shown).collect();
            for (i, a) in shown.iter().enumerate() {
                let b = &a.bounds;
                assert!(b.origin.x >= -0.01 && right(b) <= w + 0.01, "{said}: {a:?}");
                assert!(b.origin.y >= foot(&l.field), "{said}: under the field");
                assert!(foot(b) <= l.words.origin.y + 0.01, "{said}: words last");
                assert!(!overlap(b, &l.words), "{said}");
                for other in &shown[i + 1..] {
                    assert!(!overlap(b, &other.bounds), "{said}: {a:?} {other:?}");
                }
            }
        }
    }
}

#[test]
fn it_always_fits() {
    for h in (180..=1000).step_by(20) {
        for w in [220, 340, 480, 640, 900, 1400] {
            for n in [0, 5, 12, 40] {
                let (w, h) = (w as f32, h as f32);
                let presets = agents(n);
                let lits = [
                    Some(Lit::Icon(NewKind::File)),
                    n.checked_sub(1).map(Lit::Agent),
                ];
                for lit in lits.into_iter().flatten() {
                    let l = at(w, h, &presets, &LAST, Some(&lit));
                    let said = format!("{w} × {h}, {n} agents, {lit:?}");
                    let top = l.field.origin.y - if l.sign { 54.0 } else { 0.0 };
                    assert!(top >= 5.9 && l.bottom <= h - 5.9, "{said}: {l:?}");
                    assert!(find(&l, &lit).shown, "{said}: the chosen one");
                    for s in l.spots.iter().filter(|s| s.shown) {
                        assert!(foot(&s.bounds) <= l.bottom + 0.01, "{said}: {s:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_scenery_is_the_panes_foot() {
    for (w, h) in grid() {
        let s = at_size(w, h).scenery;
        assert_eq!((s.origin.x, s.size.width), (0.0, w));
        assert!((s.size.height - h * 0.46).abs() < 0.01, "{w} × {h}");
        assert!((foot(&s) - h).abs() < 0.01, "{w} × {h}");
    }
}

#[test]
fn the_divider_only_in_one_line() {
    let l = at_size(1100.0, 760.0);
    let d = l.divider.expect("in one line");
    let file = find(&l, &Lit::Icon(NewKind::File)).bounds;
    let first = find(&l, &Lit::Agent(0)).bounds;
    assert!(right(&file) < d.origin.x && right(&d) < first.origin.x);
    assert_eq!(d.size.height, 30.0);
    assert_eq!(first.origin.x - right(&file), 29.0);
    // Agents under the kinds, and no agents.
    assert!(at_size(440.0, 760.0).divider.is_none());
    assert!(
        at(1100.0, 760.0, &[], &LAST, None).divider.is_none(),
        "nothing to divide"
    );
}

/// Everything can be chosen.
fn all(_: &Lit) -> bool {
    true
}

#[test]
fn left_and_right_go_along_everything_and_wrap() {
    let l = at_size(1100.0, 760.0);
    let mut lit = Lit::Icon(NewKind::Terminal);
    for spot in l.spots.iter().skip(1) {
        lit = step(&l.spots, Some(&lit), all, Step::Right).expect("a next one");
        assert_eq!(lit, spot.lit);
    }
    assert_eq!(lit, Lit::Last(2));
    let round = step(&l.spots, Some(&lit), all, Step::Right);
    assert_eq!(round, Some(Lit::Icon(NewKind::Terminal)));
    assert_eq!(
        step(&l.spots, round.as_ref(), all, Step::Left),
        Some(Lit::Last(2))
    );
    // Nothing chosen: the first or the last.
    assert_eq!(step(&l.spots, None, all, Step::Right), round);
    assert_eq!(step(&l.spots, None, all, Step::Left), Some(Lit::Last(2)));
}

#[test]
fn up_and_down_take_the_nearest_in_the_next_row() {
    let l = at_size(1100.0, 760.0);
    let from = Lit::Agent(4);
    let down = step(&l.spots, Some(&from), all, Step::Down);
    assert_eq!(down, Some(Lit::Last(2)), "the one under it");
    let up = step(&l.spots, Some(&Lit::Last(0)), all, Step::Up).expect("a row above");
    let x = |lit: &Lit| find(&l, lit).plate.center().x;
    let away = |lit: &Lit| (x(lit) - x(&Lit::Last(0))).abs();
    let icons = l.spots.iter().filter(|s| !matches!(s.lit, Lit::Last(_)));
    let nearest = icons.map(|s| away(&s.lit)).fold(f32::MAX, f32::min);
    assert_eq!(away(&up), nearest);
    // Round from the last row to the first.
    let round = step(&l.spots, Some(&Lit::Last(1)), all, Step::Down).expect("wraps");
    assert!(!matches!(round, Lit::Last(_)));
    // One row: as ← and →.
    let one = at(1100.0, 760.0, &agents(5), &[], None);
    let from = Lit::Icon(NewKind::Terminal);
    let next = step(&one.spots, Some(&from), all, Step::Down);
    assert_eq!(next, Some(Lit::Icon(NewKind::Browser)));
    let last = step(&one.spots, Some(&from), all, Step::Up);
    assert_eq!(last, Some(Lit::Agent(4)));
}

#[test]
fn the_keys_skip_what_cant_be_chosen() {
    let l = at_size(1100.0, 760.0);
    let can = |lit: &Lit| !matches!(lit, Lit::Agent(0 | 1) | Lit::Last(_));
    let file = Lit::Icon(NewKind::File);
    let right = step(&l.spots, Some(&file), can, Step::Right);
    assert_eq!(right, Some(Lit::Agent(2)));
    // The row under has nothing to choose: as with one row.
    let down = step(&l.spots, Some(&file), can, Step::Down);
    assert_eq!(down, Some(Lit::Agent(2)));
    assert_eq!(step(&l.spots, Some(&file), |_| false, Step::Down), None);
}

#[test]
fn the_keys_reach_a_row_not_shown() {
    let presets = agents(40);
    let mut lit = Lit::Icon(NewKind::Terminal);
    let first = at(300.0, 240.0, &presets, &[], Some(&lit));
    assert!(first.spots.iter().any(|s| !s.shown), "too many to show");
    let mut seen = std::collections::HashSet::new();
    for _ in 0..first.spots.len() {
        let l = at(300.0, 240.0, &presets, &[], Some(&lit));
        let spot = find(&l, &lit);
        assert!(spot.shown, "{lit:?}");
        seen.insert(spot.row);
        lit = step(&l.spots, Some(&lit), all, Step::Down).expect("a row under");
    }
    let rows = first.spots.iter().map(|s| s.row).max().unwrap() + 1;
    assert_eq!(seen.len(), rows, "each row in turn, then round again");
}

#[test]
fn the_results_stay_clear_of_the_foot() {
    // As high as fits between the box and 24 points off the foot.
    let l = at_size(860.0, 420.0);
    let (top, most) = l.results(420.0);
    assert_eq!(top, foot(&l.field) + 10.0);
    assert_eq!(top + most, 420.0 - 24.0);
    // With room to spare, no higher than they need to be; too low, still a row or two.
    assert_eq!(at_size(860.0, 1400.0).results(1400.0).1, 350.0);
    assert_eq!(at_size(420.0, 160.0).results(160.0).1, 96.0);
}
