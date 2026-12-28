//! A part of a page someone picked (Browser 1): where it is.
//! Must not: reach a page; the tab runs the scripts.

use serde::{Deserialize, Serialize};

/// A rectangle in a page's window, in CSS pixels from the window's top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PageRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
