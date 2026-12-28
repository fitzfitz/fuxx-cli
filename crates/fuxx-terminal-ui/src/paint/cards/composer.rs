//! The column's live box, a folder tab (the designer's details): the outer box with its tab, the inner box, the rows you
//! type in with the cursor, the placeholder. Must not: paint the pills in the tab (elements over it do, `context_row`).

use super::super::grid::paint_grid;
use super::super::lines::paint_words;
use super::{Column, PLACEHOLDER, Reach};
use crate::cards::{CTX_ROW, INDENT_COLS, INNER_PAD_X, LiveDraw, Region, Rows, composer_tab};
use alacritty_terminal::vte::ansi::Rgb;
use fuxx_term::grid::{CellView, CursorView, GridSnapshot};
use fuxx_ui::components::cursor_look::PaintShape;
use fuxx_ui::components::folder_tab::{EDGE, OUTER_INSET, TAB_RISE, fit_words, paint_tab_step};
use fuxx_ui::components::text_cursor::CursorMotion;
use fuxx_ui::theme::{hsla, mix, tokens::relative_luminance};
use gpui::{App, Bounds, Corners, Pixels, Window, fill, point, px, size};
use std::time::Instant;

/// The rows of the live box as they are painted.
struct Typing {
    lines: Vec<Vec<CellView>>,
    cursor: Option<CursorView>,
    /// Nothing is typed yet and the cursor is on the first row: the placeholder shows.
    hint: bool,
}

/// A full block over a cell: its letter's colour, how much of it shows, and its place in cells.
type Block = (Rgb, f32, (f32, f32));

impl Column<'_> {
    pub(super) fn composer(
        &self,
        live: &LiveDraw,
        motion: &mut CursorMotion,
        reach: &mut Reach,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.outer_box(live, window, cx);
        reach.composer = Some((self.left, live.y, self.width));
        let inner = self.inner_box(live, window);
        let x = f32::from(inner.left()) + INNER_PAD_X;
        let typing = self.typing(live, x, reach);
        let hint = typing.hint;
        let block = self.typed_rows(typing, point(px(x), px(live.rows.y)), motion, window, cx);
        #[cfg(feature = "ui-shots")]
        {
            self.p.state.borrow_mut().hint = None;
        }
        if hint {
            let from = x + INDENT_COLS as f32 * self.cell_w;
            let room = f32::from(inner.right()) - INNER_PAD_X - from;
            self.placeholder((from, live.rows.y), room, block, window, cx);
        }
    }

    /// The box's top edge `TAB_RISE` down, the pills in a tab rising from its left.
    fn outer_box(&self, live: &LiveDraw, window: &mut Window, cx: &mut App) {
        let ui = self.p.ui;
        let (left, y) = (px(self.left), live.y);
        let (outer_fill, edge_ink) = (hsla(ui.composer_outer), hsla(ui.composer_edge));
        let body_top = y + TAB_RISE;
        let body = Bounds::new(
            point(left, px(body_top)),
            size(px(self.width), px(live.height - TAB_RISE)),
        );
        let tab = composer_tab(self.p.state.borrow().pills_w, self.width);
        let (r_tab, r_body) = (px(14.0), px(15.0));
        // Your reference (2026-11-21, "the FEELS"): the box rests on the page with a soft shadow
        // under it.
        let dark = relative_luminance(ui.card) < 0.5;
        window.paint_drop_shadows(
            body,
            Corners::all(r_body),
            &[gpui::BoxShadow {
                color: gpui::Hsla {
                    a: if dark { 0.35 } else { 0.10 },
                    ..gpui::black()
                },
                offset: point(px(0.), px(4.)),
                blur_radius: px(12.),
                spread_radius: px(0.),
                inset: false,
            }],
        );
        window.paint_quad(gpui::quad(
            body,
            Corners {
                top_left: if tab.is_some() { px(0.0) } else { r_body },
                top_right: r_body,
                bottom_left: r_body,
                bottom_right: r_body,
            },
            outer_fill,
            px(EDGE),
            edge_ink,
            gpui::BorderStyle::Solid,
        ));
        let Some(tw) = tab else { return };
        // The tab: rounded at the top, open at the bottom, its sides down past the body's edge.
        window.paint_quad(gpui::quad(
            Bounds::new(point(left, px(y)), size(px(tw), px(TAB_RISE + EDGE))),
            Corners {
                top_left: r_tab,
                top_right: r_tab,
                ..Corners::default()
            },
            outer_fill,
            gpui::Edges {
                top: px(EDGE),
                left: px(EDGE),
                right: px(EDGE),
                bottom: px(0.0),
            },
            edge_ink,
            gpui::BorderStyle::Solid,
        ));
        // No seam: the body's top edge under the tab filled over.
        window.paint_quad(fill(
            Bounds::new(
                point(left + px(EDGE), px(body_top)),
                size(px(tw - 2.0 * EDGE), px(EDGE)),
            ),
            outer_fill,
        ));
        // The concave corner where the tab steps down (`paint_tab_step`).
        paint_tab_step(
            window,
            (self.left + tw - EDGE, body_top + EDGE),
            outer_fill,
            edge_ink,
            cx,
        );
    }

    /// The inner box, inset, with its lightest edge along the top; answers its bounds.
    fn inner_box(&self, live: &LiveDraw, window: &mut Window) -> Bounds<Pixels> {
        let ui = self.p.ui;
        let side = EDGE + OUTER_INSET;
        let inner = Bounds::new(
            point(px(self.left) + px(side), px(live.y + EDGE + CTX_ROW)),
            size(
                px(self.width) - px(2.0 * side),
                px(live.height - EDGE - CTX_ROW - OUTER_INSET - EDGE),
            ),
        );
        // Its edge lit from above (your reference, 2026-11-21): a 1 pt rim behind it, brightest
        // along the top, fading down its sides.
        window.paint_quad(
            fill(
                inner.dilate(px(1.0)),
                gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(hsla(ui.composer_glow_top), 0.),
                    gpui::linear_color_stop(hsla(ui.composer_glow_bottom), 0.6),
                ),
            )
            .corner_radii(px(13.0)),
        );
        window.paint_quad(fill(inner, hsla(ui.composer_inner)).corner_radii(px(12.0)));
        inner
    }

    /// Only what you type: the first row from where the typing starts to the right-hand prompt,
    /// after a `❯` (rework); the rows under it hang under the typing, not under `❯` (your words:
    /// "the second line is supposed to align with the first line, the icon below should be
    /// empty"). Where no typing start is known, the rows as they are.
    fn typing(&self, live: &LiveDraw, x: f32, reach: &mut Reach) -> Typing {
        let rows = &live.rows;
        let mut lines = rows.lines.clone();
        let mut cursor = live.cursor;
        let (Some(crop), Some(first)) = (&live.crop, lines.first()) else {
            reach
                .regions
                .push(self.region("live".into(), rows, x, true));
            return Typing {
                lines,
                cursor,
                hint: false,
            };
        };
        let blank = CellView::blank(&self.p.theme.term_colors());
        let end = crop.cut.unwrap_or(first.len()).min(first.len());
        let from = crop.from.min(end);
        let typed = &first[from..end];
        let empty = typed.iter().all(|cell| cell.ch == ' ' || cell.ch == '\0');
        let mut row = vec![
            CellView {
                ch: '\u{276f}',
                fg: self.p.ui.accent,
                ..blank
            },
            blank,
        ];
        row.extend_from_slice(typed);
        row.resize(self.dims.cols.max(row.len()), blank);
        #[cfg(feature = "ui-shots")]
        {
            let typed: String = row.iter().map(|c| c.ch).collect();
            self.p.state.borrow_mut().typed_row = typed.trim_end().to_string();
        }
        lines[0] = row;
        for row in lines.iter_mut().skip(1) {
            row.splice(0..0, std::iter::repeat_n(blank, INDENT_COLS));
        }
        let mut hint = false;
        if let Some(cursor) = cursor.as_mut() {
            if cursor.row == 0 {
                cursor.col = cursor.col.saturating_sub(from) + INDENT_COLS;
                hint = empty;
            } else {
                cursor.col += INDENT_COLS;
            }
        }
        self.typing_regions(rows, from, x, reach);
        Typing {
            lines,
            cursor,
            hint,
        }
    }

    /// The first row's cells start `from` columns before the typing; the rows under it hang
    /// `INDENT_COLS` in.
    fn typing_regions(&self, rows: &Rows, from: usize, x: f32, reach: &mut Reach) {
        let under = x + INDENT_COLS as f32 * self.cell_w;
        reach.regions.push(Region {
            key: "live0".into(),
            x: under - from as f32 * self.cell_w,
            y: rows.y,
            bottom: rows.y + self.line_h,
            top: rows.top,
            live: true,
        });
        if rows.lines.len() > 1 {
            reach.regions.push(Region {
                key: "live".into(),
                x: under,
                y: rows.y + self.line_h,
                bottom: rows.y + rows.lines.len() as f32 * self.line_h,
                top: rows.top + 1i32,
                live: true,
            });
        }
    }

    /// The rows with the cursor over them; answers the cursor when it is a full block.
    fn typed_rows(
        &self,
        typing: Typing,
        origin: gpui::Point<Pixels>,
        motion: &mut CursorMotion,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Block> {
        let Typing { lines, cursor, .. } = typing;
        let widest = lines.iter().map(Vec::len).max().unwrap_or(0);
        let snap = GridSnapshot {
            // (Its typing rows may run `INDENT_COLS` past the terminal's.)
            cols: widest.max(self.dims.cols),
            rows: lines.len(),
            lines,
            cursor,
            alt_screen: false,
            display_offset: 0,
            clears: self.clears,
            blocks: Vec::new(),
        };
        let (theme, m) = (self.p.theme, self.p.metrics);
        let look = self.p.cursor.look(&snap, theme, motion, Instant::now());
        let block = look
            .as_ref()
            .filter(|c| c.shape == PaintShape::Block)
            .map(|c| (c.text, c.alpha, c.at));
        // (No fill: the inner box shows through the cells' default background.)
        let none = Bounds::new(origin, size(px(0.0), px(0.0)));
        paint_grid(snap, theme, m, none, origin, look, |_| {}, window, cx);
        block
    }

    /// The agent box's style (the designer): the terminal's font and size, dim, from the
    /// cursor's own cell after `❯ ` (no gap: your words, 2026-11-22), "…" when it doesn't fit.
    /// Under a full block on that cell its first letter takes the block's letter colour (as a
    /// typed one does).
    fn placeholder(
        &self,
        (from, y): (f32, f32),
        room: f32,
        block: Option<Block>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let m = self.p.metrics;
        let dim = self.p.ui.text_dim;
        let cols = (room / self.cell_w).floor().max(0.0) as usize;
        let words = fit_words(PLACEHOLDER, cols);
        let mut paint = |words: &str, ink: Rgb| {
            paint_words(
                words,
                &[(words.len(), ink)],
                m.font.clone(),
                m.font_size,
                point(px(from), px(y)),
                m.line_height,
                window,
                cx,
            );
        };
        paint(&words, dim);
        if let Some((ink, alpha, at)) = block
            && at == (INDENT_COLS as f32, 0.0)
            && let Some(first) = words.chars().next()
        {
            paint(&first.to_string(), mix(dim, ink, alpha));
        }
        #[cfg(feature = "ui-shots")]
        {
            self.p.state.borrow_mut().hint = Some((words, from));
        }
    }
}
