use super::*;

fn gap(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

#[test]
fn a_cubic_runs_from_its_start_to_its_end() {
    let pts = cubic((0., 0.), (0., 12.), (24., 0.), (24., 12.), 16);
    assert_eq!(pts.len(), 17);
    assert_eq!(pts[0], (0., 0.));
    assert_eq!(pts[16], (24., 12.));
    // Its middle is between the two ends (this curve's is the centre).
    let (mx, my) = pts[8];
    assert!(
        (mx - 12.).abs() < 0.01 && (my - 6.).abs() < 0.01,
        "{:?}",
        pts[8]
    );
}

#[test]
fn points_along_a_line_are_never_further_apart_than_the_step() {
    let pts = along(&[(0., 0.), (10., 0.), (10., 7.)], 0.5);
    assert_eq!(pts.first(), Some(&(0., 0.)));
    assert_eq!(pts.last(), Some(&(10., 7.)));
    for w in pts.windows(2) {
        assert!(gap(w[0], w[1]) <= 0.5 + 1e-4, "{w:?}");
    }
    // The corner is on it.
    assert!(pts.iter().any(|p| gap(*p, (10., 0.)) < 1e-4));
}

/// Chore 46: no frame of fuxx draws a path (each batch costs a whole-window MSAA pass): no
/// source file calls GPUI's path painting.
#[test]
fn no_source_paints_paths() {
    let needle = ["paint", "_path("].concat();
    let mut found = Vec::new();
    let mut dirs = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "rs")
                && std::fs::read_to_string(&path).unwrap().contains(&needle)
            {
                found.push(path);
            }
        }
    }
    assert!(found.is_empty(), "paths painted in {found:?}");
}

/// A see-through stroke: each dot's alpha is cut so the about `OVERLAP` dots over a point add
/// up to the stroke's own (an opaque one stays opaque, none stays none).
#[test]
fn overlapping_dots_add_up_to_the_strokes_alpha() {
    for a in [0.1f32, 0.45, 0.8] {
        let each = dot_alpha(a);
        let together = 1.0 - (1.0 - each).powf(OVERLAP);
        assert!((together - a).abs() < 1e-4, "{a}: {each} → {together}");
    }
    assert_eq!(dot_alpha(1.0), 1.0);
    assert_eq!(dot_alpha(0.0), 0.0);
}

#[test]
fn one_point_or_none_stays_as_it_is() {
    assert_eq!(along(&[(3., 4.)], 0.5), vec![(3., 4.)]);
    assert!(along(&[], 0.5).is_empty());
}

#[test]
fn an_arc_keeps_to_its_circle_with_both_ends_on_it() {
    use std::f32::consts::PI;
    let mut pts = Vec::new();
    arc(&mut pts, (10., 10.), 8., 0., PI);
    assert!(gap(pts[0], (18., 10.)) < 1e-3);
    assert!(gap(pts[pts.len() - 1], (2., 10.)) < 1e-3);
    // Clockwise as drawn: y grows downwards.
    assert!(pts[pts.len() / 2].1 > 17.);
    for p in &pts {
        assert!((gap(*p, (10., 10.)) - 8.).abs() < 1e-3, "{p:?}");
    }
}
