//! What the off-screen scenes read and set (the `ui-shots` feature only). Must not: be called by the app.

use super::TerminalView;
use fuxx_term::blocks::Block;
use fuxx_term::status::Status;
use fuxx_term::terminal::{TermEvent, TerminalCore};
use fuxx_terminal_ui::blocks as block_view;
use fuxx_terminal_ui::blocks::Refusal;
use fuxx_ui::components::cursor_look;
use fuxx_ui::components::cursor_look::Frames;
use gpui::{Bounds, Context, Pixels, point, size};
use std::time::{Duration, Instant};

/// Where the chip's three buttons were laid out, which are enabled, and whether Rerun is (UI
/// screenshots).
pub type ChipButtonsShot = ([Option<Bounds<Pixels>>; 3], [bool; 3], Result<(), Refusal>);

/// A top left corner, window points (`shot_pills_and_composer`).
pub type Spot = (f32, f32);

impl TerminalView {
    /// The scenes' `cat` stands in for a zsh with fuxx's marks (M11ab's card view needs them),
    /// and a mark was seen (the card cache reads the segments again).
    pub fn shot_integrated(&mut self) {
        self.integration = Some(true);
        self.marks_seen += 1;
    }

    /// The card view's last frame: whether it drew cards, and the terminal's size then.
    /// Last frame's rows to point into: (key, x, y, bottom, live).
    pub fn shot_card_regions(&self) -> Vec<(String, f32, f32, f32, bool)> {
        self.cards
            .borrow()
            .regions
            .iter()
            .map(|r| (r.key.clone(), r.x, r.y, r.bottom, r.live))
            .collect()
    }

    /// The column's scroll from its bottom, and a way to set it (the scenes scroll up).
    pub fn shot_card_scroll(&self) -> f32 {
        self.cards.borrow().scroll
    }

    pub fn shot_scroll_cards(&mut self, by: f32) {
        let mut cards = self.cards.borrow_mut();
        cards.scroll = (cards.scroll + by).clamp(0.0, cards.max_scroll);
    }

    pub fn shot_typed_row(&self) -> String {
        self.cards.borrow().typed_row.clone()
    }

    /// Whether the empty column's welcome shows (the last frame drew cards, only the prompt).
    pub fn shot_welcome(&self) -> bool {
        self.cards_on.get() && fuxx_terminal_ui::cards::is_empty_column(&self.cards.borrow().items)
    }

    /// The card view's placeholder as drawn and its left edge (none: not drawn).
    pub fn shot_hint(&self) -> Option<(String, f32)> {
        self.cards.borrow().hint.clone()
    }

    /// The composer's pill row as laid out last frame, its width (UI screenshots).
    pub fn shot_pills_w(&self) -> f32 {
        self.cards.borrow().pills_w
    }

    /// Where the pill row was laid out, and the composer's top left, in the last frame (window
    /// points; UI screenshots).
    pub fn shot_pills_and_composer(&self) -> (Option<Spot>, Option<Spot>) {
        let cards = self.cards.borrow();
        (cards.pills_at, cards.composer.map(|(x, y, _)| (x, y)))
    }

    /// The cards' fold rows in view, (x, y, width, height) (chore 30).
    pub fn shot_card_folds(&self) -> Vec<(f32, f32, f32, f32)> {
        self.cards
            .borrow()
            .hits
            .iter()
            .filter_map(|h| h.fold)
            .collect()
    }

    pub fn shot_card_count(&self) -> usize {
        self.cards.borrow().hits.len()
    }

    pub fn shot_cards(&self) -> (bool, fuxx_term::term_dims::TermDims, (f32, f32)) {
        (self.cards_on.get(), self.core.dims(), self.card_cell.get())
    }

    /// Write `text` into the screen as if the program had printed it (UI screenshots).
    pub fn show_text(&self, text: &str) {
        self.core.show_local(text);
    }

    /// The status tracker found `status`: passed on as `on_term_event` passes its answers
    /// (`TerminalEvent::StatusChanged` to the workspace), for scenes with no agent to make one.
    pub fn shot_status(&self, status: Status, cx: &mut Context<Self>) {
        self.status_changed(status, cx);
    }

    /// `text` as the program's output, as the app takes it from the bytes on: the screen, then
    /// each command mark as `on_term_event` takes it (UI screenshots).
    pub fn shot_output(&mut self, text: &str, cx: &mut Context<Self>) {
        for mark in self.core.show_local(text) {
            self.on_term_event(TermEvent::Command(mark), cx);
        }
    }

    /// Count this terminal's window as the key window (an off-screen window never is).
    pub fn pretend_key_window(&self) {
        self.shot_key_window.set(true);
    }

    /// Where cell (`col`, `row`) was last painted.
    pub fn cell_bounds(&self, col: usize, row: usize) -> Option<Bounds<Pixels>> {
        let l = self.layout.get()?;
        Some(Bounds::new(
            point(
                l.origin.x + l.cell_width * col as f32,
                l.origin.y + l.line_height * row as f32,
            ),
            size(l.cell_width, l.line_height),
        ))
    }

    /// The block whose gutter the pointer is over (or was, until the chip goes).
    pub fn hovered_block(&self) -> Option<&str> {
        self.hovered_block.as_deref()
    }

    /// The open chip: its label, buttons and where it was laid out.
    pub fn chip_shot(&self) -> Option<(String, [&'static str; 3], Bounds<Pixels>)> {
        let chip = self.chip(&self.theme.ui())?;
        let gutter = self.gutter.borrow();
        let (block, _, _) = gutter.drawn(self.hovered_block.as_deref()?)?;
        let label = block_view::chip_label(block.outcome, block.cmd.as_deref());
        Some((label, chip.buttons, self.chip_bounds.get()?))
    }

    /// Send `bytes` to the program as a query reply would go (not typed: no snap, no hide).
    pub fn write_to_program(&self, bytes: &[u8]) {
        self.core.write(bytes);
    }

    /// Where the grid was last painted (its cells, without the padding).
    pub fn grid_bounds(&self) -> Option<Bounds<Pixels>> {
        let l = self.layout.get()?;
        Some(Bounds::new(
            l.origin,
            size(
                l.cell_width * l.dims.cols as f32,
                l.line_height * l.dims.rows as f32,
            ),
        ))
    }

    /// The selected text, if any.
    pub fn selection_text(&self) -> Option<String> {
        self.core.selection_text()
    }

    /// Every block's id, oldest first.
    pub fn block_ids(&self) -> Vec<String> {
        self.core.blocks().into_iter().map(|b| b.id).collect()
    }

    /// Its terminal (what a dragged block carries).
    pub fn shot_core(&self) -> TerminalCore {
        self.core.clone()
    }

    /// Every block, oldest first.
    pub fn shot_blocks(&self) -> Vec<Block> {
        self.core.blocks()
    }

    /// Lines the view is scrolled up from the live bottom.
    pub fn display_offset(&self) -> usize {
        self.core.display_offset()
    }

    /// The open chip's buttons: where each was laid out, which are enabled, and whether
    /// Rerun is (or why not).
    pub fn chip_buttons_shot(&self) -> Option<ChipButtonsShot> {
        let chip = self.chip(&self.theme.ui())?;
        let enabled = block_view::chip_enabled(chip.cmd.is_some(), chip.has_output, chip.rerun);
        Some((self.chip_button_bounds.get(), enabled, chip.rerun))
    }

    /// Where the open chip's command (the block's drag handle) was laid out.
    pub fn chip_command_shot(&self) -> Option<Bounds<Pixels>> {
        self.chip(&self.theme.ui())?.cmd?;
        self.chip_command_bounds.get()
    }

    /// The bytes sent as input since the last call.
    pub fn take_sent(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.sent)
    }

    /// The redraws the cursor asked for at its last paint.
    pub fn cursor_frames(&self) -> Frames {
        self.motion.borrow().frames
    }

    /// Make the cursor's last change `ago` old, as if nothing had touched it since (the breath's
    /// rest, M11n, without waiting five minutes).
    pub fn age_breath(&self, ago: Duration) {
        self.motion.borrow_mut().changed = Instant::now()
            .checked_sub(ago)
            .expect("the clock goes back that far");
    }

    /// The cursor's glide, if one was set going.
    pub fn cursor_glide(&self) -> Option<cursor_look::Glide> {
        self.motion.borrow().glide()
    }

    /// The sparks flying now.
    pub fn live_sparks(&self) -> usize {
        self.motion.borrow().live_sparks()
    }

    /// How many keystrokes have sparked.
    pub fn spark_bursts(&self) -> u64 {
        self.motion.borrow().spark_bursts()
    }

    /// The block picked with ⇧⌘↑ / ⇧⌘↓ or a click on its bar (M11l Task 5), by id.
    pub fn chosen_block(&self) -> Option<&str> {
        self.chosen_block.as_deref()
    }
}
