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

/// Points along the arc about `centre` of radius `r` from angle `from` to `to` (radians, y
/// down), about 2 pt apart, both ends included.
pub fn arc(pts: &mut Vec<(f32, f32)>, (cx, cy): (f32, f32), r: f32, from: f32, to: f32) {
    let steps = ((r * (to - from).abs()) / 2.0).ceil().max(1.0) as usize;
    for k in 0..=steps {
        let a = from + (to - from) * k as f32 / steps as f32;
        pts.push((cx + r * a.cos(), cy + r * a.sin()));
    }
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
#[path = "strokes_tests.rs"]
mod tests;
