//! What the status bar's popovers are made of (M11bo), drawn once for Resources, Network and Ports: the frame, the gauges,
//! a workspace's title that folds, a tab's row and the smaller ones, and what they remember. Must not: read processes,
//! ports or the network, or know what a figure means.

mod frame;
mod gauge;
mod rows;
mod state;

pub(super) use frame::{Frame, above_bar, frame, lift, note};
#[cfg(feature = "ui-shots")]
pub(crate) use frame::{HEADER, WIDTH};
pub(super) use gauge::{Head, Part, cells, gauge_box, pips};
pub(super) use rows::{
    Block, Figures, Go, SmallRow, TabRow, Title, figures, fold, padded, quiet_line, small_row,
    tab_block, tile, title,
};
pub(crate) use state::{Fold, Folds, Shades, Sort, Whose};
