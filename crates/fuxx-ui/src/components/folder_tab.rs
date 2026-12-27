//! The composer both boxes draw (a terminal's cards and the agent box): a box whose context pills sit in a folder tab on its
//! top edge. Its sizes, the concave step beside the tab, and a placeholder cut to fit. Must not: know what is typed in it.

use gpui::{App, Bounds, Window, point, px, size};

use crate::icons::Icon;

/// The box's 1 pt edge, and its inner box this far in from its sides and bottom.
pub const EDGE: f32 = 1.0;
pub const OUTER_INSET: f32 = 5.0;
/// The folder-tab composer (the designer's details): the context pills sit in a tab that rises
/// `TAB_RISE` above the box's top edge, `PILL_H` tall, `TAB_PAD` in from the tab's sides,
/// `PILL_GAP` apart.
pub const TAB_RISE: f32 = 25.0;
pub const PILL_H: f32 = 22.0;
pub const TAB_PAD: f32 = 3.0;
pub const PILL_GAP: f32 = 4.0;
/// A folder or branch pill's widest; its name ends in "…" past it.
pub const PILL_MAX: f32 = 160.0;

/// The radius of the concave step where a composer's folder tab meets its box (both boxes).
pub const TAB_STEP: f32 = 8.0;

/// The concave corner where a composer's folder tab steps down to its box, from the corner
/// `(x, y)` (the tab's right edge's left side, the box's top edge's bottom side), radius
/// `TAB_STEP`: only the wedge inside the curve in the box's colour (it covers the tab's and the
/// box's straight edges there) and the curved edge. Nothing outside the curve is painted, so
/// the box's shadow there shows as it falls (the lead designer's review, 2026-11-22: a
/// page-coloured square cut it with a hard step). Both boxes draw it, as two SVG sprites (paths
/// cost the GPU a whole-window pass each, 2026-11-25).
pub fn paint_tab_step(
    window: &mut Window,
    (x, y): (f32, f32),
    fill: gpui::Hsla,
    edge: gpui::Hsla,
    cx: &App,
) {
    paint_step_shapes(
        window,
        (x, y),
        [(Icon::TabStepFill, fill), (Icon::TabStepEdge, edge)],
        cx,
    );
}

/// `paint_tab_step` mirrored, for a tab whose step is on its left (the plan tab, flush with the
/// box's right edge: the 2026-11-25 chores): (`x`, `y`) is the step's bottom-right corner.
pub fn paint_tab_step_left(
    window: &mut Window,
    (x, y): (f32, f32),
    fill: gpui::Hsla,
    edge: gpui::Hsla,
    cx: &App,
) {
    paint_step_shapes(
        window,
        (x - TAB_STEP, y),
        [(Icon::TabStepFillLeft, fill), (Icon::TabStepEdgeLeft, edge)],
        cx,
    );
}

/// A step's two sprites in the `TAB_STEP` square whose bottom-left corner is (`x`, `y`).
fn paint_step_shapes(
    window: &mut Window,
    (x, y): (f32, f32),
    shapes: [(Icon, gpui::Hsla); 2],
    cx: &App,
) {
    let square = Bounds::new(
        point(px(x), px(y - TAB_STEP)),
        size(px(TAB_STEP), px(TAB_STEP)),
    );
    for (shape, color) in shapes {
        let _ = window.paint_svg(
            square,
            shape.path().into(),
            None,
            Default::default(),
            color,
            cx,
        );
    }
}

/// A placeholder in `cols` cells (fuxx's own words, one cell a character): whole when it fits,
/// else cut with "…" in the last cell.
pub fn fit_words(words: &str, cols: usize) -> String {
    if words.chars().count() <= cols {
        return words.to_string();
    }
    if cols == 0 {
        return String::new();
    }
    let mut cut: String = words.chars().take(cols - 1).collect();
    cut.push('\u{2026}');
    cut
}

#[cfg(test)]
#[path = "folder_tab_tests.rs"]
mod tests;
