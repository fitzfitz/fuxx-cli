//! Whether a browser tab's page shows this frame: a page drawn over its pane covers what fuxx draws there and takes its
//! clicks. Must not: know how a page is drawn, or draw anything.

/// What decides whether a browser tab's page shows this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Showing {
    /// Its tab is the active tab of a pane of the workspace on screen.
    pub tab_shown: bool,
    /// One of fuxx's overlays is open (`Overlays::any`).
    pub overlay_open: bool,
    /// A drag is under way (a divider, the sidebar's edge, a sidebar row, a pane tab), or the
    /// sidebar is sliding over the panes.
    pub dragging: bool,
}

/// The hide rule: the page shows only while its tab is on screen and nothing of fuxx's is drawn
/// over it or dragged across it. A native view covers GPUI's drawing and takes its clicks, so
/// anything GPUI draws there must not be hidden under it.
pub fn page_hidden(s: Showing) -> bool {
    !s.tab_shown || s.overlay_open || s.dragging
}

/// Which of fuxx's overlays are open: the boxes, panels, menus and popovers drawn over the
/// window. One open hides every page (`page_hidden`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Overlays {
    /// What the shell's one slot holds (`OverlaySlot`): a box, a menu, a popover, a panel.
    pub open: bool,
    /// The sidebar footer's "+ New" menu.
    pub new_menu: bool,
    /// A browser tab's address suggestions.
    pub suggestions: bool,
}

impl Overlays {
    pub fn any(&self) -> bool {
        self.open || self.new_menu || self.suggestions
    }
}

#[cfg(test)]
#[path = "showing_tests.rs"]
mod tests;
