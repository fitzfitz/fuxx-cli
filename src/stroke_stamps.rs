//! Chore 46: strokes drawn without paths. GPUI paints every batch of paths through a whole-window
//! 4× MSAA pass, which a frame redrawn at 120 Hz while you scroll can't afford; a line here is a
//! run of round quads (each `width` across, overlapping), which the GPU draws as one instanced
//! batch with everything else.

use gpui::{Hsla, Window, point, px, size};

/// A cubic Bézier from `p0` (controls `c1`, `c2`) to `p3`, as `n` straight segments (`n + 1`
/// points, the ends exact).
pub fn cubic(
    p0: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
    p3: (f32, f32),
    n: usize,
) -> Vec<(f32, f32)> {
    let n = n.max(1);
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            if i == 0 {
                p0
            } else if i == n {
                p3
            } else {
                (
                    a * p0.0 + b * c1.0 + c * c2.0 + d * p3.0,
                    a * p0.1 + b * c1.1 + c * c2.1 + d * p3.1,
                )
            }
        })
        .collect()
}

/// Points along the polyline `pts`, its first and last included, none further than `step`
/// from the one before.
pub fn along(pts: &[(f32, f32)], step: f32) -> Vec<(f32, f32)> {
    let Some(&first) = pts.first() else {
        return Vec::new();
    };
    let mut out = vec![first];
    for w in pts.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        let n = (len / step).ceil().max(1.0) as usize;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            out.push(if i == n {
                (x1, y1)
            } else {
                (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
            });
        }
    }
    out
}

/// About how many dots cover a point of a stroke: they are `width / OVERLAP` apart.
pub const OVERLAP: f32 = 3.0;

/// Each dot's alpha for a stroke of alpha `a`: the `OVERLAP` dots over a point add up to `a`.
pub fn dot_alpha(a: f32) -> f32 {
    if a >= 1.0 || a <= 0.0 {
        return a.clamp(0.0, 1.0);
    }
    1.0 - (1.0 - a).powf(1.0 / OVERLAP)
}

/// A stroke `width` wide along the polyline `pts` (window points), in `color` (a see-through one
/// keeps its alpha, `dot_alpha`).
pub fn paint(window: &mut Window, pts: &[(f32, f32)], width: f32, color: Hsla) {
    let r = width / 2.0;
    let color = Hsla {
        a: dot_alpha(color.a),
        ..color
    };
    for (x, y) in along(pts, width / OVERLAP) {
        window.paint_quad(
            gpui::fill(
                gpui::Bounds::new(point(px(x - r), px(y - r)), size(px(width), px(width))),
                color,
            )
            .corner_radii(px(r)),
        );
    }
}

#[cfg(test)]
mod tests {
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
}
