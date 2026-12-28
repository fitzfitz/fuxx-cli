//! The view as a tab's (`fuxx_workspace::tab`). Must not: name the workspace; seating it is its host's.

use super::TerminalView;
use fuxx_terminal_ui::layout::KIND;
use fuxx_workspace::tab::TabItem;
use gpui::Context;

impl TabItem for TerminalView {
    const KIND: &'static str = KIND;

    /// Shown, so an adopted session fetches its screen now (once; reopening, M10a). Panes in a split take less padding.
    fn placed(&mut self, split: bool, _: &mut Context<Self>) -> bool {
        self.attach();
        self.set_split(split)
    }
}
