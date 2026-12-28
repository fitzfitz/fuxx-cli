//! The view's canvas: fits the terminal to the space it is given, then paints its screen or its card column, and moves
//! the cursor's clock on. Must not: read the view's fields (`render` hands it what it needs).

use super::TerminalView;
use super::mouse::follow_mouse;
use crate::blocks as block_view;
use crate::cards::{CardFrame, CardsState, card_mode, inset};
use crate::paint::{
    BlockMarks, CardPaint, GridLayout, GutterPaint, layout_cards, paint_cards, paint_grid,
    pane_dims,
};
use fuxx_term::grid;
use fuxx_term::links::Link;
use fuxx_term::term_dims::CellPx;
use fuxx_term::terminal::TerminalCore;
use fuxx_ui::components::cell_metrics::CellMetrics;
use fuxx_ui::components::cursor_look::Frames;
use fuxx_ui::components::text_cursor::{CursorMotion, CursorSettings};
use fuxx_ui::theme::{Theme, UiColors};
use fuxx_ui::typeface::Typeface;
use gpui::{
    App, Bounds, CursorStyle, Entity, Hitbox, HitboxBehavior, IntoElement, Pixels, Styled, Window,
    canvas,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

/// What one frame of the canvas needs, read in `render`; the cells are the view's, written as
/// the canvas lays out and paints.
pub(super) struct Screen {
    pub(super) view: Entity<TerminalView>,
    pub(super) core: TerminalCore,
    pub(super) theme: Theme,
    pub(super) ui: UiColors,
    pub(super) split: bool,
    pub(super) cursor: CursorSettings,
    pub(super) motion: Rc<RefCell<CursorMotion>>,
    pub(super) resized_at: Rc<Cell<Option<Instant>>>,
    pub(super) layout: Rc<Cell<Option<GridLayout>>>,
    /// The link to underline.
    pub(super) link: Option<Link>,
    pub(super) blocks: Blocks,
    pub(super) cards: Cards,
}

/// Command blocks (M11l) in the gutter.
pub(super) struct Blocks {
    pub(super) on: bool,
    pub(super) chosen: Option<String>,
    pub(super) hovered: Option<String>,
    pub(super) gutter: Rc<RefCell<GutterPaint>>,
}

/// Card view (M11ab): what decides on it that is known before the width is, and its state.
pub(super) struct Cards {
    /// The settings ask for it.
    pub(super) wanted: bool,
    pub(super) integrated: bool,
    pub(super) alt_screen: bool,
    pub(super) marks_seen: u64,
    pub(super) utc_offset: i64,
    pub(super) chosen: Option<String>,
    pub(super) state: Rc<RefCell<CardsState>>,
    /// Whether this frame drew cards.
    pub(super) on: Rc<Cell<bool>>,
    pub(super) line_h: Rc<Cell<f32>>,
    pub(super) cell: Rc<Cell<(f32, f32)>>,
}

/// What laying out answers and painting takes.
struct Laid {
    metrics: CellMetrics,
    /// The first cell's place.
    origin: gpui::Point<Pixels>,
    hitbox: Hitbox,
    /// The card column, in card view.
    cards: Option<(CardFrame, u64)>,
}

impl Screen {
    pub(super) fn element(self) -> impl IntoElement {
        canvas(
            move |bounds, window, cx| {
                let laid = self.lay_out(bounds, window, cx);
                (self, laid)
            },
            |bounds, (screen, laid), window, cx| screen.paint(bounds, laid, window, cx),
        )
        .size_full()
    }

    /// Measure cells, fit the terminal inside the padding of the space we were given, remember
    /// the layout for hit-testing. The hitbox is the whole pane: a click in the padding lands on
    /// the nearest cell.
    fn lay_out(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Laid {
        let metrics = CellMetrics::measure(Typeface::get(cx), window);
        let (cell_w, line_h) = (metrics.cell_width, metrics.line_height);
        let of = &self.cards;
        let width = f32::from(bounds.size.width);
        let cards = card_mode(of.wanted, of.integrated, of.alt_screen, width);
        of.on.set(cards);
        of.line_h.set(f32::from(line_h));
        of.cell.set((f32::from(cell_w), f32::from(line_h)));
        let grid = GridLayout::fit(inset(bounds, self.split), cell_w, line_h);
        let sent = self.core.resize(
            pane_dims(cards, bounds, self.split, cell_w, line_h),
            CellPx {
                width: f32::from(cell_w).round() as u16,
                height: f32::from(line_h).round() as u16,
            },
        );
        if sent {
            self.resized_at.set(Some(Instant::now()));
        }
        let grid = GridLayout {
            dims: self.core.dims(),
            ..grid
        };
        // In card view the grid isn't laid out over the pane (the cards and the live box place
        // their rows).
        self.layout.set((!cards).then_some(grid));
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        // The column laid out now (its composer's place before the pills over it are placed:
        // `FollowComposer`).
        let cards = cards.then(|| {
            layout_cards(
                &self.core,
                &of.state,
                of.marks_seen,
                of.utc_offset,
                self.split,
                &self.theme,
                &metrics,
                bounds,
            )
        });
        Laid {
            metrics,
            origin: grid.origin,
            hitbox,
            cards,
        }
    }

    /// Draw the current screen or the card column, ask for the cursor's next redraw, set the
    /// pointer, follow the mouse.
    fn paint(&self, bounds: Bounds<Pixels>, laid: Laid, window: &mut Window, cx: &mut App) {
        let in_cards = laid.cards.is_some();
        match laid.cards {
            Some(column) => self.paint_column(bounds, column, &laid.metrics, window, cx),
            None => self.paint_screen(bounds, laid.origin, &laid.metrics, window, cx),
        }
        self.next_redraw(window, cx);
        let on_link = !in_cards && self.link.is_some() && window.modifiers().platform;
        let style = if on_link {
            CursorStyle::PointingHand
        } else {
            CursorStyle::IBeam
        };
        window.set_cursor_style(style, &laid.hitbox);
        // Move/up anywhere in the window, so a drag that leaves the pane keeps going (the card
        // view drags, selects and releases as the grid does, final review #1). Paint-phase
        // registrations last for one frame.
        follow_mouse(&self.view, &laid.hitbox, window);
    }

    fn paint_column(
        &self,
        bounds: Bounds<Pixels>,
        column: (CardFrame, u64),
        metrics: &CellMetrics,
        window: &mut Window,
        cx: &mut App,
    ) {
        let paint = CardPaint {
            core: &self.core,
            state: &self.cards.state,
            split: self.split,
            theme: &self.theme,
            ui: &self.ui,
            chosen: self.cards.chosen.as_deref(),
            metrics,
            bounds,
            cursor: &self.cursor,
        };
        paint_cards(&paint, column, &mut self.motion.borrow_mut(), window, cx);
    }

    fn paint_screen(
        &self,
        bounds: Bounds<Pixels>,
        origin: gpui::Point<Pixels>,
        metrics: &CellMetrics,
        window: &mut Window,
        cx: &mut App,
    ) {
        // With command blocks on, the blocks in view come with the screen, under the same lock
        // (the viewport and 8 rows below, plus the chosen block); nothing is read for them
        // otherwise.
        let mut snap = match self.blocks.on {
            true => self
                .core
                .snapshot_with_blocks(self.blocks.chosen.as_deref()),
            false => self.core.snapshot(),
        };
        if let Some(link) = &self.link {
            let offset = self.core.display_offset();
            grid::underline_cells(&mut snap, link.start, link.end, offset);
        }
        let look = self.cursor.look(
            &snap,
            &self.theme,
            &mut self.motion.borrow_mut(),
            Instant::now(),
        );
        let blocks = std::mem::take(&mut snap.blocks);
        // The chip stops before a right prompt: each command row's cells, from this frame's
        // screen (one row per block in view).
        let runs = blocks
            .iter()
            .map(|b| {
                let row = usize::try_from(b.cmd_row).ok()?;
                block_view::right_run(snap.lines.get(row)?, |c| {
                    (c.ch == ' ' || c.ch == '\0') && !c.spacer
                })
            })
            .collect();
        let marks = BlockMarks {
            blocks,
            runs,
            dims: (snap.cols, snap.rows),
            split: self.split,
            hovered: self.blocks.hovered.as_deref(),
        };
        let mut painted = None;
        paint_grid(
            snap,
            &self.theme,
            metrics,
            bounds,
            origin,
            look,
            |window| painted = Some(marks.paint(&self.ui, metrics, bounds, origin, window)),
            window,
            cx,
        );
        self.keep_gutter(painted.unwrap_or_default(), cx);
    }

    /// Keep what the gutter drew for the pointer. The chip stays while output leaves its block
    /// where it was; once the block moves (output scrolled it, a clear, a reflow) or isn't drawn
    /// any more, it closes. Compared by where the command row is drawn: the scrollback cap can
    /// rotate lines with no other sign. A right prompt that came or went on its row only lays the
    /// chip out again.
    fn keep_gutter(&self, painted: GutterPaint, cx: &mut App) {
        let gutter = &self.blocks.gutter;
        let (moved, run_changed) = match self.blocks.hovered.as_deref() {
            Some(id) => {
                let before = gutter.borrow().drawn(id).map(|(_, t, r)| (t, r));
                let after = painted.drawn(id).map(|(_, t, r)| (t, r));
                (before.map(|b| b.0) != after.map(|a| a.0), before != after)
            }
            None => (false, false),
        };
        *gutter.borrow_mut() = painted;
        if moved {
            self.view.update(cx, |this, cx| {
                if this.hide_chip() {
                    cx.notify();
                }
            });
        } else if run_changed {
            self.view.update(cx, |_, cx| cx.notify());
        }
    }

    /// The next redraw the cursor needs (none when still).
    fn next_redraw(&self, window: &mut Window, cx: &mut App) {
        let frames = self.motion.borrow().frames;
        match frames {
            Frames::EveryFrame => window.request_animation_frame(),
            Frames::Breath => self.view.update(cx, |this, cx| this.breathe(window, cx)),
            Frames::None => {}
        }
    }
}
