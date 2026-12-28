//! What a terminal's frame paints, as functions of what it is given: `grid` (a screen and its command blocks' bars),
//! `cards` (the card view's column), `lines` (rows of cells and words), `fixed_screen` (the Preferences preview). They
//! stay in one crate: the build has no link-time optimisation, so a loop over cells is best compiled whole. Must not:
//! know the view.

mod cards;
mod fixed_screen;
mod grid;
mod lines;

#[cfg(feature = "ui-shots")]
pub use cards::PLACEHOLDER;
pub(crate) use cards::{CardPaint, layout_cards, paint_cards};
pub use fixed_screen::paint_fixed_screen;
pub(crate) use grid::{BlockMarks, GridLayout, GutterPaint, paint_grid, pane_dims};
