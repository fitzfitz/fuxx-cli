//! A row's menu, as it is drawn: under its row, or over it where the window ends.
//!
//! Must not: decide what is in it (`menu.rs`).

use std::time::Duration;

use fuxx_ui::components::over_page::surface;
use fuxx_ui::components::panel_edge::{Edge, is_dark, washes};
use fuxx_ui::components::popup::{Placement, placed};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, Div, MouseMoveEvent, Window, div,
    ease_out_quint, point, prelude::*, px,
};

use super::measure::ROW;
use super::menu::{Does, Item};
use super::view::bounds_of;
use super::{BranchSwitcher, Line};

const WIDTH: f32 = 248.0;
const CORNER: f32 = 12.0;
const PAD: f32 = 5.0;
const CAN: f32 = 32.0;
const CANT: f32 = 46.0;
const RULE: f32 = 11.0;
/// Between it and its row, and the window's edge.
const GAP: f32 = 3.0;
const MARGIN: f32 = 8.0;
/// Its right edge from the popup's.
const RIGHT: f32 = 14.0;
/// How far it slides in.
const SLIDE: f32 = 4.0;

/// How tall it is, its edge too.
fn height(items: &[Item]) -> f32 {
    let tall = |item: &Item| match item {
        Item::Rule => RULE,
        Item::Can { .. } => CAN,
        Item::Cant { .. } => CANT,
    };
    items.iter().map(tall).sum::<f32>() + 2.0 * (PAD + 1.0)
}

/// Its top, for a row from `top` to `top + ROW` in a window `window_h` tall; whether it is over the row.
pub(super) fn top_for(top: f32, tall: f32, window_h: f32) -> (f32, bool) {
    let under = top + ROW + GAP;
    if under + tall + MARGIN <= window_h {
        return (under, false);
    }
    ((top - GAP - tall).max(MARGIN), true)
}

impl BranchSwitcher {
    /// The open menu; none: its row isn't there, or wasn't drawn yet.
    pub(super) fn menu_view(
        &self,
        ui: &UiColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let own = |line: &Line| matches!(line, Line::Row(i) if self.rows[*i].target == menu.target);
        let at = self.lines.iter().position(own)?;
        let panel = self.panel_bounds.get()?;
        let list = self.scroll.bounds();
        let top = f32::from(list.top() + self.scroll.offset().y) + self.heights.tops[at];
        let items = self.menu_items();
        let window_h = f32::from(window.viewport_size().height);
        let (top, over) = top_for(top, height(&items), window_h);
        let left = f32::from(panel.right()) - RIGHT - WIDTH;

        let lit = self.menu_lit();
        let mut place = 0;
        let rows: Vec<AnyElement> = items
            .iter()
            .map(|item| {
                let can = matches!(item, Item::Can { .. });
                let row = item_view(item, can && lit.as_ref() == Some(item), ui);
                if !can {
                    return row.into_any_element();
                }
                let own = place;
                place += 1;
                row.id(("branch-menu", own))
                    .cursor_pointer()
                    .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                        this.point_in_menu(own, cx)
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.point_in_menu(own, cx);
                        this.run_lit(window, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let edge = Edge::soft(ui);
        let raised = if is_dark(ui) { 0.055 } else { 0.0 };
        let from = if over { SLIDE } else { -SLIDE };
        let ease = Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint());
        let menu = div()
            .relative()
            .flex()
            .flex_col()
            .w(px(WIDTH))
            .rounded(px(CORNER))
            .border_1()
            .border_color(edge.rim)
            .bg(hsla(ui.panel).blend(hsla(ui.text).opacity(raised)))
            .shadow(edge.lift)
            .p(px(PAD))
            .text_size(px(text::UI))
            .text_color(hsla(ui.text))
            .occlude()
            .children(rows)
            .child(surface(px(CORNER), px(1.0)))
            .child(bounds_of(self.menu_bounds.clone()))
            .with_animation(("branch-menu-in", self.selected), ease, move |menu, t| {
                menu.opacity(t).top(px(from * (1.0 - t)))
            });
        let at = point(px(left), px(top));
        Some(placed(Placement::at(at).over(), menu))
    }
}

fn item_view(item: &Item, lit: bool, ui: &UiColors) -> Div {
    let w = washes(ui);
    let small = |words: String| {
        div()
            .text_size(px(text::META))
            .text_color(hsla(ui.text_faint))
            .child(words)
    };
    let row = div().flex_none().px(px(9.0)).rounded(px(7.0));
    match item {
        Item::Rule => {
            let line = div().h(px(1.0)).mx(px(4.0)).bg(w.rule);
            div().flex_none().h(px(RULE)).pt(px(5.0)).child(line)
        }
        Item::Can { does, label, keys } => {
            let bad = *does == Does::Delete;
            let light = match bad {
                true => hsla(ui.menu_danger).opacity(0.14),
                false => w.pick,
            };
            row.h(px(CAN))
                .flex()
                .items_center()
                .justify_between()
                .when(bad, |d| d.text_color(hsla(ui.menu_danger)))
                .when(lit, |d| d.bg(light))
                .child(*label)
                .child(small(keys.to_string()))
        }
        Item::Cant { label, why } => row
            .h(px(CANT))
            .flex()
            .flex_col()
            .justify_center()
            .text_color(hsla(ui.text_faint))
            .child(*label)
            .child(small(why.clone()).line_height(px(15.0)).truncate()),
    }
}
