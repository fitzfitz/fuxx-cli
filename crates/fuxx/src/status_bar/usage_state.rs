//! What the window keeps of the usage strip and its popover (M11ap): where they were drawn, and what is hovered. Must
//! not: draw them (`usage_item`, `usage_popover`) or read usage (`agent_catalog` keeps it).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use fuxx_ui::components::hover_delay::HoverDelay;
use gpui::{Bounds, Pixels};

/// Where each agent's row of the usage list was drawn, by agent name.
type RowsAt = Rc<RefCell<Vec<(&'static str, Bounds<Pixels>)>>>;

/// What the window keeps of the strip and its popover.
#[derive(Default)]
pub(crate) struct UsageItem {
    /// Where the strip was last drawn (a press there opens the popover, never counts as "outside").
    pub(super) strip_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The agent whose detail shows beside the list (its row hovered).
    pub(super) detail: Option<&'static str>,
    /// The scenes hover the rows there.
    pub(super) rows_at: RowsAt,
    /// Whether the pointer is on the strip or the popover, and whether it is open.
    pub(super) hover: HoverDelay,
}

/// What the scenes set and read.
#[cfg(feature = "ui-shots")]
impl UsageItem {
    /// Open with `detail`'s row hovered, or closed.
    pub(crate) fn show_for_shots(&mut self, detail: Option<&'static str>) {
        match detail {
            Some(_) => self.hover.open_now(),
            None => self.hover.close(),
        }
        self.detail = detail;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.hover.is_open()
    }

    pub(crate) fn detail(&self) -> Option<&'static str> {
        self.detail
    }

    pub(crate) fn strip(&self) -> Option<Bounds<Pixels>> {
        self.strip_at.get()
    }

    pub(crate) fn first_row(&self) -> Option<(&'static str, Bounds<Pixels>)> {
        self.rows_at.borrow().first().copied()
    }
}
