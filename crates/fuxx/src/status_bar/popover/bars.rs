//! Bars over time in a popover (M11bo): a gauge's, stacked by whose they are on a flat base, and a row's own small ones.
//! Must not: know what a bar counts, or how long one lasts.

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{Div, div, prelude::*, px};

/// A gauge's bars: their height, the gap and the corners, and the base each stands on.
const TALL: f32 = 34.0;
const GAP: f32 = 2.0;
const CORNER: f32 = 2.5;
const BASE: f32 = 2.0;
/// How much of the height the tallest takes.
const TALLEST: f32 = 0.94;
/// How strong the other parts stay while one is pointed at.
const DIMMED: f32 = 0.22;
/// A row's: their height, one's width, the gap, and the least of one.
const SMALL: f32 = 18.0;
const SMALL_WIDE: f32 = 3.0;
const SMALL_GAP: f32 = 1.5;
const SMALL_LEAST: f32 = 1.5;

/// A part of every bar: its colour, and its amount in each.
pub(in crate::status_bar) struct Series {
    pub color: Rgb,
    pub amounts: Vec<f64>,
}

/// A gauge's bars, the first of `parts` lowest. The others dim while `pointed` is one of them.
pub(in crate::status_bar) fn bars(parts: &[Series], pointed: Option<usize>, ui: &UiColors) -> Div {
    let amounts: Vec<&[f64]> = parts.iter().map(|p| &p.amounts[..]).collect();
    let all = heights(&amounts, TALL * TALLEST).into_iter().map(|tall| {
        let top = tall.iter().rposition(|h| *h > 0.0);
        let inside = tall.into_iter().enumerate().filter(|(_, h)| *h > 0.0);
        let inside = inside.map(|(which, h)| {
            div()
                .flex_none()
                .h(px(h))
                .bg(hsla(parts[which].color))
                .when(top == Some(which), |d| d.rounded_t(px(CORNER)))
                .when(pointed.is_some_and(|p| p != which), |d| d.opacity(DIMMED))
        });
        let base = div()
            .flex_none()
            .h(px(BASE))
            .rounded_b(px(CORNER))
            .bg(hsla(ui.spaces.empty));
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col_reverse()
            .child(base)
            .children(inside)
    });
    div().flex().gap(px(GAP)).h(px(TALL)).children(all)
}

/// A row's own bars, `full` as tall as they go.
pub(in crate::status_bar) fn small_bars(amounts: &[f64], full: f64, color: Rgb) -> Div {
    let bar = |amount: &f64| {
        let tall = (amount / full.max(f64::MIN_POSITIVE)) as f32 * SMALL;
        div()
            .flex_none()
            .w(px(SMALL_WIDE))
            .h(px(tall.clamp(SMALL_LEAST, SMALL)))
            .rounded_t(px(SMALL_GAP))
            .bg(hsla(color))
    };
    div()
        .flex_none()
        .flex()
        .items_end()
        .gap(px(SMALL_GAP))
        .h(px(SMALL))
        .children(amounts.iter().map(bar))
}

/// How tall each part of each bar is, the tallest bar `tall`: a list for every bar, its parts in `parts`' order.
fn heights(parts: &[&[f64]], tall: f32) -> Vec<Vec<f32>> {
    let count = parts.first().map_or(0, |p| p.len());
    let bar = |i: usize| parts.iter().map(move |p| p[i]);
    let top = (0..count).map(|i| bar(i).sum::<f64>()).fold(0.0, f64::max);
    let height = |amount: f64| match top > 0.0 {
        true => (amount / top * f64::from(tall)) as f32,
        false => 0.0,
    };
    (0..count).map(|i| bar(i).map(height).collect()).collect()
}

#[cfg(test)]
#[path = "bars_tests.rs"]
mod tests;
