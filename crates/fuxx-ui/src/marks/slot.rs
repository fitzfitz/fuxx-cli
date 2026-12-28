//! Where a status mark sits in a row, and how big it is there.

use fuxx_term::status::Status;
use gpui::{Div, div, prelude::*, px};

use crate::theme::tokens::size::STATUS_MARK;

/// The slot a status mark (or a header's chevron) sits in; a waiting mark fills it.
pub const MARK_SLOT: f32 = 14.0;

/// A waiting mark is drawn bigger than the others.
pub fn mark_size(status: Status) -> f32 {
    if status == Status::Waiting {
        MARK_SLOT
    } else {
        STATUS_MARK
    }
}

/// `mark` in the middle of its slot.
pub fn mark_slot(mark: impl IntoElement) -> Div {
    div()
        .flex_none()
        .size(px(MARK_SLOT))
        .flex()
        .items_center()
        .justify_center()
        .child(mark)
}
