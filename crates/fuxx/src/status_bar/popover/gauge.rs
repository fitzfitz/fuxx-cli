//! The two gauges at a popover's top (M11bo): a name, a figure and what it is out of over a meter, the chosen one lit; the
//! meter that is cells filled by parts, and a row's own small cells. Must not: know what a part stands for.

use std::time::Duration;

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use fuxx_workspace::status::{Gauge, fill};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Div, FontWeight, SharedString, Stateful,
    Window, div, prelude::*, px, relative,
};

use super::frame::lift;

/// A gauge's figure, and its cells: their height, and the gap and corners of a few and of many.
const FIGURE: f32 = 24.0;
/// Every meter's place, bars being the tallest: a gauge is one size in all the views.
const METER: f32 = 34.0;
const CELL: f32 = 26.0;
const FEW: (f32, f32) = (3.0, 4.0);
const MANY: (f32, f32) = (2.0, 2.5);
const MANY_FROM: usize = 15;
/// A cell's rise, and how long after the one before it starts.
const RISE_ONE: Duration = Duration::from_millis(500);
const RISE_APART: Duration = Duration::from_millis(14);
/// How strong the other parts stay while one is pointed at.
const DIMMED: f32 = 0.3;
/// A row's small cell, and the least of one that is still seen.
const PIP: f32 = 6.0;
const PIP_LEAST: f32 = 1.5;

/// What a gauge says over its meter.
pub(in crate::status_bar) struct Head {
    pub id: &'static str,
    pub icon: Option<Icon>,
    pub name: &'static str,
    pub beside: String,
    pub figure: String,
    /// The rows go by it.
    pub on: bool,
    /// The keyboard's cursor is on it.
    pub hot: bool,
}

pub(in crate::status_bar) fn gauge_box(
    head: Head,
    meter: Div,
    ui: UiColors,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let ink = if head.on { ui.text } else { ui.text_dim };
    let name = div()
        .flex()
        .items_center()
        .gap(px(5.0))
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(12.0))
        .text_color(hsla(ink))
        .children(head.icon.map(|kind| icon(kind, px(11.0), hsla(ink))))
        .child(head.name);
    let line = div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(16.0))
        .text_size(px(text::META))
        .text_color(hsla(ui.text_dim))
        .child(name)
        .child(head.beside);
    let figure = div()
        .h(px(30.0))
        .flex()
        .items_center()
        .text_size(px(FIGURE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(head.figure);
    let (on, hot) = (head.on, head.hot);
    div()
        .id(head.id)
        .flex_1()
        .min_w_0()
        .px(px(10.0))
        .pt(px(9.0))
        .pb(px(11.0))
        .rounded(px(10.0))
        .cursor_pointer()
        .when(on, |d| d.bg(hsla(lift(&ui, 0.06))))
        .when(hot, |d| d.bg(hsla(lift(&ui, if on { 0.10 } else { 0.03 }))))
        .when(!on, |d| d.hover(move |s| s.bg(hsla(lift(&ui, 0.03)))))
        .child(line)
        .child(figure)
        .child(
            div()
                .h(px(METER))
                .flex()
                .flex_col()
                .justify_end()
                .child(meter),
        )
        .on_click(click)
}

/// One part of a meter: how much of the gauge it is, in its unit.
pub(in crate::status_bar) struct Part {
    pub color: Rgb,
    pub value: f64,
    pub name: SharedString,
}

/// `gauge`'s cells filled by `parts` from the left; the others dim while `pointed` is one of them. `rising`: they come up one
/// after another.
pub(in crate::status_bar) fn cells(
    gauge: &Gauge,
    parts: &[Part],
    pointed: Option<usize>,
    rising: bool,
    ui: &UiColors,
) -> Div {
    let (gap, corner) = if gauge.cells < MANY_FROM { FEW } else { MANY };
    let values: Vec<f64> = parts.iter().map(|p| p.value).collect();
    let filled = fill(gauge, &values).into_iter().enumerate();
    let all = filled.map(|(i, inside)| {
        let mut at = 0.0;
        let inside = inside.into_iter().map(move |(which, share)| {
            let part = &parts[which];
            let name = part.name.clone();
            let (from, to) = (at, at + share);
            at = to;
            div()
                .id(("part", i * parts.len() + which))
                .flex_none()
                .h_full()
                .w(relative(share))
                .bg(hsla(part.color))
                .when(from < 0.01, |d| d.rounded_l(px(corner)))
                .when(to > 0.99, |d| d.rounded_r(px(corner)))
                .when(pointed.is_some_and(|p| p != which), |d| d.opacity(DIMMED))
                .tooltip(move |_, cx| cx.new(|_| Tip(name.clone())).into())
        });
        let cell = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .rounded(px(corner))
            .bg(hsla(ui.spaces.empty))
            .children(inside);
        match rising {
            true => rise(cell, i),
            false => cell.into_any_element(),
        }
    });
    div()
        .flex()
        .items_end()
        .gap(px(gap))
        .h(px(CELL))
        .children(all)
}

/// `cell`, the `i`th, coming up from a quarter of its height, `RISE_APART` after the one before it.
fn rise(cell: Div, i: usize) -> AnyElement {
    let wait = RISE_APART * i as u32;
    let all = wait + RISE_ONE;
    let from = wait.as_secs_f32() / all.as_secs_f32();
    let up = Animation::new(all).with_easing(move |t| {
        let t = ((t - from) / (1.0 - from)).clamp(0.0, 1.0);
        gpui::ease_out_quint()(t).clamp(0.0, 1.0)
    });
    cell.with_animation(("rise", i), up, |cell, t| {
        let part = |from: f32| from + (1.0 - from) * t;
        cell.h(px(CELL * part(0.25))).opacity(part(0.35))
    })
    .into_any_element()
}

/// A row's own cells, each as full as `full` says, `tall`.
pub(in crate::status_bar) fn pips(full: &[f32], color: Rgb, tall: f32) -> Div {
    let pip = |full: &f32| {
        div()
            .flex_none()
            .h(px(tall))
            .w(px((full * PIP).max(PIP_LEAST)))
            .rounded(px(if *full < 0.5 { 1.0 } else { 2.0 }))
            .bg(hsla(color))
    };
    div()
        .flex_none()
        .flex()
        .gap(px(2.0))
        .children(full.iter().map(pip))
}
