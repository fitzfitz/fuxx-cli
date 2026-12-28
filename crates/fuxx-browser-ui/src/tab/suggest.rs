//! The rows under the address field: visited pages, then a search for what is typed. Must not: open one.

use fuxx_ui::components::list::{self, Ends, FromNone, StepRule};

use fuxx_ui::components::popup::{self, Placement};
use gpui::{
    AnyElement, App, ClickEvent, Context, MouseButton, MouseDownEvent, div, point, prelude::*, px,
};

use crate::history::{self, BrowserHistory, Visit, search_label};
use crate::settings::BrowserSettings;
use fuxx_ui::icons::{Icon, glyph};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::text;

use super::{BrowserTab, browser_tab_title};

/// A suggestion row, the widest its title gets (its address takes the rest), and the
/// popover's padding.
const ROW: f32 = 30.0;
const TITLE_MAX: f32 = 320.0;
const POPOVER_PAD: f32 = 4.0;

/// A row under the address field.
#[derive(Clone, Debug, PartialEq)]
pub enum Suggestion {
    Visited(Visit),
    /// The last row: search for what was typed.
    Search(String),
}

impl BrowserTab {
    /// Whether the suggestions are open: the field shows, is being typed in, and has text.
    pub fn suggestions_open(&self, cx: &App) -> bool {
        cx.global::<BrowserSettings>().address_bar
            && self
                .editing
                .as_ref()
                .is_some_and(|e| e.typed && !e.input.read(cx).text().trim().is_empty())
    }

    /// The rows under the field for what is typed: visited pages, then the search.
    pub(super) fn suggestions(&self, cx: &mut App) -> Vec<Suggestion> {
        let Some(editing) = &self.editing else {
            return Vec::new();
        };
        let typed = editing.input.read(cx).text().trim().to_string();
        if typed.is_empty() {
            return Vec::new();
        }
        let now = fuxx_base::clock::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        // Only what "Keep history and data" kept: none while it is off.
        let keep = cx.global::<BrowserSettings>().keep_data;
        let mut rows: Vec<Suggestion> = if keep {
            history::suggest(BrowserHistory::list(cx), &typed, now)
                .into_iter()
                .cloned()
                .map(Suggestion::Visited)
                .collect()
        } else {
            Vec::new()
        };
        rows.push(Suggestion::Search(typed));
        rows
    }

    /// ↑ / ↓ in the field: the previous or next row (from none, ↓ is the first; ↑ above the
    /// first is none again).
    pub(super) fn choose(&mut self, delta: i32, cx: &mut Context<Self>) {
        let n = self.suggestions(cx).len();
        let Some(editing) = &mut self.editing else {
            return;
        };
        if n == 0 {
            return;
        }
        let rule = StepRule {
            ends: Ends::NoneAtEnds,
            from_none: FromNone::ByDirection,
            selectable: None,
        };
        editing.chosen = list::step(editing.chosen, n, delta, &rule);
        cx.notify();
    }

    /// The suggestions under the field, over the page (which hides while they show).
    pub(super) fn popover(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.suggestions_open(cx) {
            return None;
        }
        let field = self.field_bounds.get()?;
        let chosen = self.editing.as_ref().and_then(|e| e.chosen);
        let rows = self.suggestions(cx);
        let hover = ui.panel_hover;
        let rows = rows.into_iter().enumerate().map(|(i, row)| {
            let (icon, line, detail, url) = match row {
                Suggestion::Visited(v) => {
                    let title = browser_tab_title(&v.url, &v.title);
                    (Icon::Globe, title, Some(v.url.clone()), v.url)
                }
                Suggestion::Search(typed) => (
                    Icon::Search,
                    search_label(&typed),
                    None,
                    history::search_url(&typed),
                ),
            };
            let picked = chosen == Some(i);
            div()
                .id(("browser-suggestion", i))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .h(px(ROW))
                .px(px(8.0))
                .rounded(px(5.0))
                .cursor_pointer()
                .when(picked, |r| r.bg(hsla(ui.row_active)))
                .when(!picked, |r| r.hover(move |s| s.bg(hsla(hover))))
                .overflow_hidden()
                .child(glyph(icon, ui.text_dim))
                .child(
                    div()
                        .flex_shrink_1()
                        .min_w(px(0.0))
                        .max_w(px(TITLE_MAX))
                        .truncate()
                        .text_color(hsla(ui.text))
                        .child(line),
                )
                .when_some(detail, |r, detail| {
                    r.child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(px(text::META))
                            .text_color(hsla(ui.text_faint))
                            .child(detail),
                    )
                })
                // Its press is its own: the field keeps the keyboard until the row opens.
                .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation()
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_from_field(&url, window, cx)
                }))
        });
        let panel = div()
            .flex()
            .flex_col()
            .w(field.size.width)
            .p(px(POPOVER_PAD))
            .rounded(px(8.0))
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .shadow(vec![gpui::BoxShadow {
                color: gpui::Hsla {
                    a: 0.3,
                    ..hsla(ui.shadow)
                },
                offset: point(px(0.0), px(6.0)),
                blur_radius: px(18.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .text_size(px(text::NAME))
            .children(rows);
        let at = point(field.left(), field.bottom() + px(4.0));
        Some(popup::placed(
            Placement::at(at).snap_to_window().over(),
            panel,
        ))
    }
}
