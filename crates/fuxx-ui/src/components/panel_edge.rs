//! How a panel over the window ends: its rim, its corners and its shadow; and the thin coats a soft panel fills with.
//!
//! Must not: lay out a panel (`overlay_panel`).

use gpui::{BoxShadow, Hsla, point, px};

use crate::theme::tokens::relative_luminance;
use crate::theme::{UiColors, hsla};

/// A panel's 1 px rim, its corners, and the shadow that lifts it off the window.
pub struct Edge {
    pub rim: Hsla,
    pub radius: f32,
    pub lift: Vec<BoxShadow>,
}

impl Edge {
    /// The panels': a solid line and one shadow.
    pub fn plain(ui: &UiColors) -> Self {
        Self {
            rim: hsla(ui.panel_border),
            radius: 10.0,
            lift: vec![cast(ui, 0.3, 8.0, 24.0, 0.0)],
        }
    }

    /// A line you barely see, and a shadow in four soft layers (the branch popup's, M11bp).
    pub fn soft(ui: &UiColors) -> Self {
        let dark = is_dark(ui);
        let layer = |on_dark, on_light, down, blur, spread| {
            let a = if dark { on_dark } else { on_light };
            cast(ui, a, down, blur, spread)
        };
        Self {
            rim: washes(ui).rim,
            radius: 16.0,
            lift: vec![
                layer(0.22, 0.06, 1.0, 2.0, 0.0),
                layer(0.24, 0.07, 6.0, 14.0, -2.0),
                layer(0.38, 0.14, 22.0, 44.0, -8.0),
                layer(0.42, 0.20, 48.0, 88.0, -20.0),
            ],
        }
    }
}

/// The text's colour in thin coats, for what a soft panel fills and rules.
#[derive(Clone, Copy, Debug)]
pub struct Washes {
    /// The lit row.
    pub pick: Hsla,
    /// A button, a well.
    pub soft: Hsla,
    /// A hairline.
    pub rule: Hsla,
    pub rim: Hsla,
}

pub fn washes(ui: &UiColors) -> Washes {
    let [pick, soft, rule, rim] = if is_dark(ui) {
        [0.085, 0.055, 0.07, 0.08]
    } else {
        [0.075, 0.05, 0.085, 0.09]
    };
    let coat = |a| Hsla { a, ..hsla(ui.text) };
    Washes {
        pick: coat(pick),
        soft: coat(soft),
        rule: coat(rule),
        rim: coat(rim),
    }
}

/// Whether the panels are dark.
pub fn is_dark(ui: &UiColors) -> bool {
    relative_luminance(ui.panel) < relative_luminance(ui.text)
}

/// A shadow of strength `a`, `down` and as wide as `blur` and `spread` make it.
pub(super) fn cast(ui: &UiColors, a: f32, down: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color: Hsla {
            a,
            ..hsla(ui.shadow)
        },
        offset: point(px(0.0), px(down)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }
}
