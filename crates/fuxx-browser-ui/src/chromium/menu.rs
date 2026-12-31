//! A page's list to choose from (`<select>`), as a menu of fuxx's: Chrome's own opens in a window it doesn't have. Under
//! the closed list, by the mouse or the keys. Must not: change the page; `view` tells it what was chosen.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, MouseButton, MouseDownEvent, Pixels, Point, ScrollHandle,
    SharedString, Window, div, prelude::*, px,
};

use fuxx_browser::cdp::hands::Choices;
use fuxx_text::fuzzy::Needle;
use fuxx_ui::components::list::{self, CLAMP, StepRule};
use fuxx_ui::components::menu_row::{ITEM, RowLook, menu_row};
use fuxx_ui::components::overlay_panel::raised;
use fuxx_ui::components::popup::{self, Placement};
use fuxx_ui::icons::Icon;
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};

/// It scrolls past this many rows.
const ROWS: f32 = 12.0;
const PAD: f32 = 4.0;

pub(super) struct Menu {
    pub(super) choices: Choices,
    /// The one the keys or the pointer are on.
    pub(super) lit: Option<usize>,
    scroll: ScrollHandle,
}

/// What a key does to an open menu.
#[derive(Debug, PartialEq)]
pub(super) enum Key {
    Moved,
    Chosen(usize),
    Closed,
    /// Nothing, and the page doesn't get it.
    Kept,
}

impl Menu {
    pub(super) fn new(choices: Choices) -> Self {
        let menu = Self {
            lit: choices.chosen,
            choices,
            scroll: ScrollHandle::new(),
        };
        menu.follow();
        menu
    }

    /// `key` (GPUI's name), which types `types`.
    pub(super) fn key(&mut self, key: &str, types: Option<&str>) -> Key {
        let on = |i: &usize| self.choices.options[*i].on;
        let selectable: Vec<usize> = (0..self.choices.options.len()).filter(on).collect();
        let rule = StepRule {
            selectable: Some(&selectable),
            ..CLAMP
        };
        let len = self.choices.options.len();
        let next = match key {
            "escape" | "tab" => return Key::Closed,
            "enter" | "space" => {
                let lit = self.lit.filter(|i| selectable.contains(i));
                return lit.map_or(Key::Closed, Key::Chosen);
            }
            "up" => list::step(self.lit, len, -1, &rule),
            "down" => list::step(self.lit, len, 1, &rule),
            "home" => selectable.first().copied(),
            "end" => selectable.last().copied(),
            _ => types.and_then(|typed| self.starting(typed, &selectable)),
        };
        if next.is_none() || next == self.lit {
            return Key::Kept;
        }
        self.lit = next;
        self.follow();
        Key::Moved
    }

    /// The next of `selectable` whose words start with `typed`, round from the lit one.
    fn starting(&self, typed: &str, selectable: &[usize]) -> Option<usize> {
        let typed = Needle::new(typed);
        let starts = |i: &&usize| typed.starts(&self.choices.options[**i].label);
        let after = selectable.partition_point(|i| Some(*i) <= self.lit);
        let round = selectable[after..].iter().chain(&selectable[..after]);
        round.filter(starts).copied().next()
    }

    /// The row an option is drawn in: a group has one of its own before its first.
    fn row_of(&self, option: usize) -> usize {
        let options = &self.choices.options[..=option];
        let mut before: Option<&str> = None;
        let mut headings = 0;
        for o in options {
            let group = o.group.as_deref();
            headings += usize::from(group.is_some() && group != before);
            before = group;
        }
        option + headings
    }

    fn follow(&self) {
        if let Some(lit) = self.lit {
            self.scroll.scroll_to_item(self.row_of(lit));
        }
    }

    /// The menu at `at` of the window, at least `width` wide. `pick`: the option pressed, or none when the press was
    /// elsewhere.
    pub(super) fn draw(
        &self,
        at: Point<Pixels>,
        width: Pixels,
        ui: UiColors,
        pick: impl Fn(Option<usize>, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let pick = Rc::new(pick);
        let shut = pick.clone();
        let mut rows: Vec<AnyElement> = vec![];
        let mut group: Option<&str> = None;
        for (i, option) in self.choices.options.iter().enumerate() {
            let its = option.group.as_deref();
            if let Some(name) = its.filter(|_| its != group) {
                rows.push(heading(name, ui));
            }
            group = its;
            let look = RowLook {
                icon: (self.choices.chosen == Some(i)).then_some(Icon::Check),
                label: SharedString::from(option.label.clone()),
                keys: None,
                on: option.on,
                danger: false,
                lit: self.lit == Some(i),
            };
            let pick = pick.clone();
            let row = menu_row(("page-choice", i), look, &ui).flex_none();
            rows.push(
                row.when(option.on, |row| {
                    row.hover(move |s| s.bg(hsla(ui.panel_hover)))
                        .on_click(move |_: &ClickEvent, window, cx| pick(Some(i), window, cx))
                })
                .into_any_element(),
            );
        }
        let panel = div()
            .id("page-choices")
            .occlude()
            // The page keeps the keyboard.
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_mouse_down_out(move |_: &MouseDownEvent, window, cx| shut(None, window, cx))
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .min_w(width)
            .max_w(px(480.0))
            .max_h(px(ROWS * ITEM + 2.0 * PAD))
            .p(px(PAD))
            .rounded(px(8.0))
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .shadow(vec![raised(ui)])
            .children(rows);
        popup::placed(Placement::at(at).snap(px(8.0)).over(), panel)
    }
}

fn heading(name: &str, ui: UiColors) -> AnyElement {
    div()
        .flex_none()
        .h(px(ITEM))
        .px(px(8.0))
        .flex()
        .items_center()
        .text_size(px(text::META))
        .text_color(hsla(ui.text_dim))
        .child(SharedString::from(name.to_string()))
        .into_any_element()
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
