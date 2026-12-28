//! A dropdown: the choice made, and under it, while open, the list to choose from (Settings' font, the new worktree
//! form's branch and agent). A press anywhere else closes the list.
//!
//! Must not: keep what is chosen or whether it is open (its owner does), or know what the rows stand for.

use std::rc::Rc;

use gpui::{
    Anchor, App, ClickEvent, Div, MouseButton, MouseDownEvent, SharedString, Stateful, Window, div,
    prelude::*, px,
};

use super::overlay_panel::raised;
use super::popup::{self, Placement};
use crate::theme::{UiColors, hsla};

const ROW: f32 = 28.0;
/// The list scrolls past this many rows.
const ROWS: f32 = 8.0;
/// Between the choice and its list.
const GAP: f32 = 4.0;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectRow {
    pub label: SharedString,
    /// The font family it is drawn in; none: the text's own.
    pub face: Option<SharedString>,
}

/// How a dropdown is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectLook {
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    /// Beside its words.
    pub pad: f32,
    pub text: f32,
    /// A field with an edge, else a filled pill.
    pub field: bool,
    pub list_width: f32,
}

pub struct Select {
    pub id: &'static str,
    /// What the closed one says.
    pub chosen: SelectRow,
    pub open: bool,
    pub look: SelectLook,
}

/// The dropdown `s`. `rows`, read only while it is open: the list, with whether each is the one chosen. `unfold`: to
/// be open or closed; `pick`: the row clicked.
pub fn select(
    s: Select,
    ui: UiColors,
    rows: impl FnOnce() -> Vec<(SelectRow, bool)>,
    unfold: impl Fn(&bool, &mut Window, &mut App) + 'static,
    pick: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let look = s.look;
    let unfold = Rc::new(unfold);
    let shut = unfold.clone();
    let list = s.open.then(|| {
        let list = list(s.id, look, ui, rows(), pick)
            .on_mouse_down_out(move |_: &MouseDownEvent, window, cx| shut(&false, window, cx));
        let place = Placement::here().anchor(Anchor::TopRight).snap(px(8.0));
        div()
            .absolute()
            .top(px(look.height + if look.field { GAP - 1.0 } else { GAP }))
            .right(px(if look.field { -1.0 } else { 0.0 }))
            .child(popup::placed(place.over(), list))
    });
    let plain = |d: Stateful<Div>| {
        d.bg(hsla(ui.row_active))
            .hover(move |s| s.bg(hsla(ui.row_hover)))
    };
    let field = |d: Stateful<Div>| {
        d.bg(hsla(ui.side))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .hover(move |s| s.border_color(hsla(ui.text_dim)))
    };
    div()
        .id(s.id)
        .relative()
        .flex_none()
        .w(px(look.width))
        .h(px(look.height))
        .px(px(look.pad))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .rounded(px(look.radius))
        .map(|d| if look.field { field(d) } else { plain(d) })
        .cursor_pointer()
        .text_size(px(look.text))
        .child(words(s.chosen))
        .child(
            div()
                .text_size(px(11.0))
                .text_color(hsla(ui.text_dim))
                .child("\u{2304}"),
        )
        // Open, the press has closed it already: a click must not open it again.
        .when(!s.open, |d| {
            d.on_click(move |_: &ClickEvent, window, cx| unfold(&true, window, cx))
        })
        .children(list)
}

fn words(row: SelectRow) -> Div {
    div()
        .min_w(px(0.0))
        .truncate()
        .when_some(row.face, |d, face| d.font_family(face))
        .child(row.label)
}

fn list(
    id: &'static str,
    look: SelectLook,
    ui: UiColors,
    rows: Vec<(SelectRow, bool)>,
    pick: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let pick = Rc::new(pick);
    let row = |(i, (row, chosen)): (usize, (SelectRow, bool))| {
        let pick = pick.clone();
        div()
            .id((id, i))
            .flex_none()
            .h(px(ROW))
            .flex()
            .items_center()
            .justify_between()
            .px(px(10.0))
            .rounded(px(6.0))
            .when(chosen, |r| r.bg(hsla(ui.row_active)))
            .hover(move |s| s.bg(hsla(ui.row_hover)))
            .cursor_pointer()
            .child(words(row))
            .when(chosen, |r| {
                r.child(div().text_color(hsla(ui.accent)).child("\u{2713}"))
            })
            .on_click(move |_: &ClickEvent, window, cx| pick(&i, window, cx))
    };
    div()
        .id((id, usize::MAX))
        .occlude()
        // Its presses are its own, not the choice's under it.
        .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
            cx.stop_propagation()
        })
        .w(px(look.list_width))
        .max_h(px(ROWS * ROW + 10.0))
        .overflow_y_scroll()
        .p(px(4.0))
        .rounded(px(10.0))
        .bg(hsla(ui.panel))
        .border_1()
        .border_color(hsla(ui.panel_border))
        .shadow(vec![raised(ui)])
        .text_size(px(look.text))
        .text_color(hsla(ui.text))
        .children(rows.into_iter().enumerate().map(row))
}
