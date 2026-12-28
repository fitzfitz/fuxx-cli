//! The card view's column laid out and painted (M11ab): the page, then each item in view (`card`, `composer`), then what
//! the pointer can reach kept for the view. Must not: decide what the column holds (`crate::cards` does).

mod card;
mod composer;

use super::grid::inset;
use super::lines::paint_lines;
use crate::cards::{CacheKey, CardFrame, CardHit, CardsState, Draw, Region, Rows};
use crate::cards::{HEADER_H, SURF_PAD_TOP, SURF_PAD_X};
use alacritty_terminal::grid::Scroll;
use fuxx_term::term_dims::TermDims;
use fuxx_term::terminal::TerminalCore;
use fuxx_ui::components::cell_metrics::CellMetrics;
use fuxx_ui::components::text_cursor::{CursorMotion, CursorSettings};
use fuxx_ui::theme::tokens::{size as ui_size, text as ui_text};
use fuxx_ui::theme::{Theme, UiColors, hsla};
use gpui::{App, Bounds, Corners, Font, Pixels, Window, fill, point, px};
use std::cell::RefCell;

/// The shell box's placeholder.
pub const PLACEHOLDER: &str = "Type a command";

/// What `paint_cards` reads from (M11ab).
pub(crate) struct CardPaint<'a> {
    pub(crate) core: &'a TerminalCore,
    pub(crate) state: &'a RefCell<CardsState>,
    pub(crate) split: bool,
    pub(crate) theme: &'a Theme,
    pub(crate) ui: &'a UiColors,
    pub(crate) chosen: Option<&'a str>,
    pub(crate) metrics: &'a CellMetrics,
    /// The whole pane, padding included.
    pub(crate) bounds: Bounds<Pixels>,
    pub(crate) cursor: &'a CursorSettings,
}

/// Lay a tab's card column out for this frame (prepaint, before the elements over it are
/// placed): the column kept at the terminal's bottom, the frame read under one lock, and the
/// composer's place noted at once, so its pills follow it in the same frame (your report,
/// 2026-11-22: typing onto a second line, the folder tab was "jumpy, not directly follow").
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_cards(
    core: &TerminalCore,
    state: &RefCell<CardsState>,
    marks: u64,
    utc_offset: i64,
    split: bool,
    theme: &Theme,
    m: &CellMetrics,
    bounds: Bounds<Pixels>,
) -> (CardFrame, u64) {
    // The column keeps the terminal at its bottom: no scrolled-back screen under the cards.
    if core.display_offset() > 0 {
        core.scroll(Scroll::Bottom);
    }
    let content = inset(bounds, split);
    let line_h = f32::from(m.line_height);
    let dims = core.dims();
    let laid = core.read_term(|term, clears| {
        let shape = term.renderable_content().cursor.shape;
        let shape = (shape != alacritty_terminal::vte::ansi::CursorShape::Hidden)
            .then(|| (shape, term.cursor_style().blinking));
        let key = CacheKey {
            marks,
            clears,
            cols: dims.cols,
            rows: dims.rows,
            alt: false,
        };
        let frame = crate::cards::frame(
            term,
            &mut state.borrow_mut(),
            key,
            theme,
            line_h,
            (f32::from(content.top()), f32::from(content.size.height)),
            utc_offset,
            shape,
        );
        (frame, clears)
    });
    let live = laid.0.draws.iter().find_map(|d| match d {
        Draw::Live(live) => Some(live.y),
        _ => None,
    });
    state.borrow_mut().composer =
        live.map(|y| (f32::from(content.left()), y, f32::from(content.size.width)));
    laid
}

/// The column's measures this frame (window points), the same for every item in it.
struct Column<'a> {
    p: &'a CardPaint<'a>,
    left: f32,
    width: f32,
    /// Where the cards' text starts, inside their surface.
    text_x: f32,
    /// The rail, in the pane's left padding.
    rail_x: f32,
    line_h: f32,
    cell_w: f32,
    dims: TermDims,
    clears: u64,
    /// The interface's font and its small size (a card's header, its fold row).
    ui_font: Font,
    meta: Pixels,
}

/// From a card's top to the middle of its dot on the rail.
const DOT_DY: f32 = SURF_PAD_TOP + HEADER_H / 2.0;

impl<'a> Column<'a> {
    fn new(p: &'a CardPaint<'a>, content: Bounds<Pixels>, clears: u64, window: &Window) -> Self {
        let left = f32::from(content.left());
        Self {
            p,
            left,
            width: f32::from(content.size.width),
            text_x: left + SURF_PAD_X,
            rail_x: left - 14.0,
            line_h: f32::from(p.metrics.line_height),
            cell_w: f32::from(p.metrics.cell_width),
            dims: p.core.dims(),
            clears,
            ui_font: window.text_style().font(),
            meta: px(ui_text::META),
        }
    }

    /// Rows of cells as they are, their first cell at the cards' text.
    fn rows(&self, rows: &Rows, window: &mut Window, cx: &mut App) {
        let at = point(px(self.text_x), px(rows.y));
        paint_lines(&rows.lines, self.p.theme, self.p.metrics, at, window, cx);
    }

    /// `rows` from `x`, as the pointer selects in them.
    fn region(&self, key: String, rows: &Rows, x: f32, live: bool) -> Region {
        Region {
            key,
            x,
            y: rows.y,
            bottom: rows.y + rows.lines.len() as f32 * self.line_h,
            top: rows.top,
            live,
        }
    }
}

/// What the pointer can reach this frame: rows to select in, cards' hit areas, the composer's
/// place.
#[derive(Default)]
struct Reach {
    regions: Vec<Region>,
    hits: Vec<CardHit>,
    composer: Option<(f32, f32, f32)>,
}

/// Paint a tab in card view (note 88): the column of earlier rows, cards and the live box,
/// bottom-anchored in the pane's padding, only the rows in view read (under one lock).
pub(crate) fn paint_cards(
    p: &CardPaint,
    (frame, clears): (CardFrame, u64),
    motion: &mut CursorMotion,
    window: &mut Window,
    cx: &mut App,
) {
    let bounds = p.bounds;
    let corner = px(ui_size::CARD_RADIUS);
    window.paint_quad(
        fill(bounds, hsla(p.theme.background)).corner_radii(Corners {
            bottom_left: corner,
            bottom_right: corner,
            ..Corners::default()
        }),
    );
    let content = inset(bounds, p.split);
    let column = Column::new(p, content, clears, window);
    let mut reach = Reach::default();
    // The rail lives left of the content: the mask takes the padding in. Down and right it
    // reaches the pane's edges, so the composer's shadow falls into the padding with its round
    // corners (the lead designer's review, 2026-11-22: cut at the content it showed square; it
    // reaches 12 aside and 16 down, clear of the pane's 11 pt corners). The top still cuts the
    // column scrolled under it.
    let mask = Bounds::from_corners(
        point(bounds.left(), content.top()),
        point(bounds.right(), bounds.bottom()),
    );
    window.with_content_mask(Some(gpui::ContentMask { bounds: mask }), |window| {
        for (i, draw) in frame.draws.iter().enumerate() {
            match draw {
                Draw::Plain(rows) => {
                    let key = format!("rows:{}", rows.top.0);
                    reach
                        .regions
                        .push(column.region(key, rows, column.text_x, false));
                    column.rows(rows, window, cx);
                }
                Draw::Card(card) => {
                    // The rail runs down to the next card's dot.
                    let next = match frame.draws.get(i + 1) {
                        Some(Draw::Card(next)) => Some(next.y),
                        _ => None,
                    };
                    column.card(card, next, &mut reach, window, cx);
                }
                Draw::Live(live) => column.composer(live, motion, &mut reach, window, cx),
            }
        }
    });
    let mut state = p.state.borrow_mut();
    state.regions = reach.regions;
    state.hits = reach.hits;
    state.composer = reach.composer;
    state.origin = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    state.view_rect = (
        f32::from(content.left()),
        f32::from(content.top()),
        f32::from(content.size.width),
        f32::from(content.size.height),
    );
}
