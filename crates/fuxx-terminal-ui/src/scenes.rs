//! The sizes and rules the app's screenshot scenes check a picture against (`ui-shots` only). Must not: hold a value of
//! its own.

pub use crate::blocks::Refusal;
use crate::{blocks, cards};
use fuxx_term::term_dims::TermDims;
use gpui::{Pixels, Size};

pub const CHIP_GAP: f32 = blocks::CHIP_GAP;
pub const CHIP_HIDE_MS: u64 = blocks::CHIP_HIDE_MS;
pub const CHIP_MIN_WIDTH: f32 = blocks::CHIP_MIN_WIDTH;
pub const CHIP_PAD: f32 = blocks::CHIP_PAD;

/// How far left of the first cell a block's bar is.
pub fn gutter_x(split: bool) -> f32 {
    blocks::gutter_x(split)
}

/// The terminal's size in card view.
pub fn card_dims(pane: Size<Pixels>, split: bool, cell_w: f32, line_h: f32) -> TermDims {
    cards::card_dims(pane, split, cell_w, line_h)
}
