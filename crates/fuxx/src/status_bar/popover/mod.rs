//! What the status bar's popovers are made of (M11bo), drawn once for Resources, Network and Ports: the frame, the gauges,
//! a workspace's title that folds, a tab's row and the smaller ones, and what they remember. Must not: read processes,
//! ports or the network, or know what a figure means.

mod bars;
mod frame;
mod gauge;
mod keys;
mod parts;
mod rows;
mod state;

pub(super) use bars::{Series, bars, small_bars};
#[cfg(feature = "ui-shots")]
pub(crate) use frame::HEADER;
pub(super) use frame::{Frame, above_bar, empty, frame, lift, note};
pub(super) use gauge::{Head, Part, cells, gauge_box, pips};
pub(crate) use keys::{Act, Spot, act, does, settle};
pub(super) use parts::{Button, Figures, Hot, button, figures, one_line, tile};
pub(super) use rows::{
    Block, Go, SmallRow, TabRow, Title, fold, padded, quiet_line, small_row, tab_block, title,
};
pub(crate) use state::{Entrance, Fold, Folds, Shades, Sort, Whose};
