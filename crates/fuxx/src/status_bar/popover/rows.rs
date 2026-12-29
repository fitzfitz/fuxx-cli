//! The rows of a popover's list (M11bo): a workspace's title that folds, a tab with its tile, two lines and figures, what
//! an opened tab lists, and the line of quiet ones. Each knows its height, so a fold can slide. Must not: work out what
//! they say, or know the popover they are in.

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_ui::components::fold_group::fold_room;
use fuxx_ui::components::panel_kit::turning_chevron;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, SharedString, Stateful, Window, div,
    prelude::*, px,
};

use super::frame::lift;
use super::state::{Fold, Folds, Sort};

const TITLE: f32 = 32.0;
const ABOVE_TITLE: f32 = 6.0;
const TAB: f32 = 44.0;
const BETWEEN_TABS: f32 = 2.0;
const SMALL: f32 = 26.0;
const QUIET: f32 = 28.0;
const TILE: f32 = 28.0;
/// What an opened tab lists starts under the tab's name.
const INDENT: f32 = 46.0;
const GO: f32 = 24.0;

/// A row's hover, and an opened tab's ground.
const HOVER: f32 = 0.04;

/// Something in the list and how tall it is.
pub(in crate::status_bar) struct Block {
    pub height: f32,
    pub element: AnyElement,
}

impl Block {
    fn new(height: f32, element: impl IntoElement) -> Self {
        let element = element.into_any_element();
        Self { height, element }
    }
}

/// What an opened tab lists, with room over and under it.
pub(in crate::status_bar) fn padded(rows: Vec<Block>) -> Vec<Block> {
    let room = |tall: f32| Block::new(tall, div().flex_none().h(px(tall)));
    let mut all = vec![room(2.0)];
    all.extend(rows);
    all.push(room(6.0));
    all
}

/// `inside`, folded or open as `folds` says of `key`, sliding when that was turned last.
pub(in crate::status_bar) fn fold(
    key: Fold,
    folds: &Folds,
    inside: impl FnOnce() -> Vec<Block>,
) -> Option<Block> {
    let (open, turned) = (folds.is_open(key), folds.turned(key));
    if !open && turned.is_none() {
        return None;
    }
    let inside = inside();
    let height = inside.iter().map(|b| b.height).sum();
    let rows = inside.into_iter().map(|b| b.element).collect();
    let id = format!("{key:?}");
    let room = fold_room(id, open, turned, height, rows)?;
    Some(Block::new(if open { height } else { 0.0 }, room))
}

/// A workspace's title.
pub(in crate::status_bar) struct Title {
    pub id: ElementId,
    pub color: Rgb,
    pub name: SharedString,
    pub open: bool,
    pub turned: Option<u64>,
    /// What it says for its tabs, at its end.
    pub end: Vec<AnyElement>,
}

pub(in crate::status_bar) fn title(
    t: Title,
    ui: UiColors,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Block {
    let dot = div()
        .flex_none()
        .size(px(8.0))
        .rounded(px(3.0))
        .bg(hsla(t.color));
    let row = div()
        .id(t.id)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(TITLE))
        .mt(px(ABOVE_TITLE))
        .px(px(10.0))
        .rounded(px(8.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hsla(lift(&ui, HOVER))))
        .child(dot)
        .child(one_line(t.name).font_weight(FontWeight::SEMIBOLD))
        .child(turning_chevron(t.open, t.turned, ui.text_dim))
        .child(div().flex_1())
        .children(t.end)
        .on_click(click);
    Block::new(TITLE + ABOVE_TITLE, row)
}

/// The small button that goes to a tab, in the place of its cells while the pointer is on the row.
pub(in crate::status_bar) type Go = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A tab's row.
pub(in crate::status_bar) struct TabRow {
    /// Its own in the popover: the row, its button and its hover go by it.
    pub id: SharedString,
    pub tile: AnyElement,
    pub name: SharedString,
    pub second: SharedString,
    /// Its cells or bars; none: nothing to show.
    pub meter: Option<AnyElement>,
    pub button: Option<AnyElement>,
    pub figures: AnyElement,
    /// None: there is no tab to go to (fuxx itself).
    pub go: Option<Go>,
}

/// A tab with what it lists: `inside` it while it is `open`.
pub(in crate::status_bar) fn tab_block(
    t: TabRow,
    open: bool,
    inside: Option<Block>,
    ui: UiColors,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Block {
    let group = t.id.clone();
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .line_height(px(16.0))
        .child(one_line(t.name).font_weight(FontWeight::MEDIUM))
        .child(
            one_line(t.second)
                .text_size(px(text::META))
                .text_color(hsla(ui.text_dim)),
        );
    let has_go = t.go.is_some();
    let meter = t.meter.map(|m| {
        div()
            .flex_none()
            .child(m)
            .when(has_go, |d| d.group_hover(group.clone(), |s| s.invisible()))
    });
    let go = t.go.map(|go| go_button(&t.id, ui, go));
    // The meter and the button share the place, so the figures don't move.
    let place = div()
        .relative()
        .flex_none()
        .flex()
        .justify_end()
        .items_center()
        .min_w(px(GO))
        .h(px(GO))
        .children(meter)
        .children(go);
    let row = div()
        .id(t.id.clone())
        .group(t.id)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.0))
        .h(px(TAB))
        .pl(px(8.0))
        .pr(px(10.0))
        .rounded(px(10.0))
        .cursor_pointer()
        .when(!open, |d| d.hover(move |s| s.bg(hsla(lift(&ui, HOVER)))))
        .child(t.tile)
        .child(words)
        .children(t.button)
        .child(place)
        .child(t.figures)
        .on_click(click);
    let below = inside.as_ref().map_or(0.0, |b| b.height);
    let block = div()
        .flex_none()
        .flex()
        .flex_col()
        .mb(px(BETWEEN_TABS))
        .rounded(px(10.0))
        .when(open, |d| d.bg(hsla(lift(&ui, HOVER))))
        .child(row)
        .children(inside.map(|b| b.element));
    Block::new(TAB + below + BETWEEN_TABS, block)
}

fn go_button(row: &SharedString, ui: UiColors, go: Go) -> impl IntoElement + use<> {
    div()
        .id(SharedString::from(format!("{row}-go")))
        .absolute()
        .right_0()
        .size(px(GO))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.0))
        .invisible()
        .group_hover(row.clone(), |s| s.visible())
        .hover(move |s| s.bg(hsla(lift(&ui, 0.10))))
        .child(icon(Icon::ArrowUpRight, px(13.0), hsla(ui.text_dim)))
        .tooltip(|_, cx| cx.new(|_| Tip("Go to tab".into())).into())
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            go(event, window, cx);
        })
}

/// A line in an opened tab: a program, or a host.
pub(in crate::status_bar) struct SmallRow {
    pub id: ElementId,
    pub name: SharedString,
    /// Beside the name, dim.
    pub beside: Option<SharedString>,
    pub meter: Option<AnyElement>,
    pub figures: AnyElement,
    /// Nothing of it goes on: its name is dim too.
    pub still: bool,
    pub tip: SharedString,
}

pub(in crate::status_bar) fn small_row(r: SmallRow, ui: UiColors) -> Block {
    let dim = hsla(ui.text_dim);
    let tip = r.tip;
    let row = div()
        .id(r.id)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(SMALL))
        .pl(px(INDENT))
        .pr(px(10.0))
        .when(r.still, |d| d.text_color(dim))
        .child(one_line(r.name))
        .children(r.beside.map(|b| div().flex_none().text_color(dim).child(b)))
        .child(div().flex_1())
        .children(r.meter.map(|m| div().flex_none().mr(px(4.0)).child(m)))
        .child(r.figures)
        .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into());
    Block::new(SMALL, row)
}

/// The line that stands for the quiet ones, and folds them again.
pub(in crate::status_bar) fn quiet_line(
    words: String,
    key: Fold,
    end: Option<AnyElement>,
    ui: UiColors,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Block {
    // The workspaces' line stands where a title would.
    let of_workspaces = key == Fold::QuietWorkspaces;
    let (height, above, indent) = match of_workspaces {
        true => (TITLE, ABOVE_TITLE, 26.0),
        false => (QUIET, 0.0, INDENT),
    };
    let row = div()
        .id(SharedString::from(format!("{key:?}-line")))
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .h(px(height))
        .mt(px(above))
        .pl(px(indent))
        .pr(px(10.0))
        .rounded(px(8.0))
        .cursor_pointer()
        .text_color(hsla(ui.text_dim))
        .hover(move |s| s.bg(hsla(lift(&ui, HOVER))).text_color(hsla(ui.text)))
        .child(words)
        .children(end)
        .on_click(click);
    Block::new(height + above, row)
}

/// A row's two figures.
pub(in crate::status_bar) struct Figures {
    pub id: ElementId,
    pub text: [String; 2],
    pub widths: [f32; 2],
    /// The one the rows go by stands out.
    pub sort: Sort,
    /// Not in an open title, whose tabs speak for themselves.
    pub strong: bool,
    /// What the first says on hover.
    pub tip: Option<String>,
}

pub(in crate::status_bar) fn figures(f: Figures, ui: UiColors) -> AnyElement {
    let key = usize::from(f.sort == Sort::Second);
    let strong = f.strong;
    let figure = |(i, (words, width)): (usize, (String, f32))| {
        div()
            .id(i)
            .flex_none()
            .w(px(width))
            .flex()
            .justify_end()
            .whitespace_nowrap()
            .text_color(hsla(ui.text_dim))
            .when(i == key && strong, |d| {
                d.text_color(hsla(ui.text))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .child(words)
    };
    let all = f.text.into_iter().zip(f.widths).enumerate().map(figure);
    let mut all: Vec<Stateful<Div>> = all.collect();
    if let Some(tip) = f.tip.map(SharedString::from) {
        let first = all.remove(0);
        let first = first.tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into());
        all.insert(0, first);
    }
    div()
        .id(f.id)
        .flex_none()
        .flex()
        .children(all)
        .into_any_element()
}

/// A tab's picture on its soft square.
pub(in crate::status_bar) fn tile(picture: AnyElement, ui: UiColors) -> AnyElement {
    div()
        .flex_none()
        .size(px(TILE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .bg(hsla(lift(&ui, 0.08)))
        .child(picture)
        .into_any_element()
}

/// Words on one line, cut short with `…` when they don't fit.
fn one_line(words: SharedString) -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(words)
}
