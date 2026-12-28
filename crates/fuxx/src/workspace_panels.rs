//! The right sidebar's panels, in its strip's order (Arch 3c): each module makes its own record (`panel`), and the frame
//! (`right_sidebar`) draws whichever is chosen. A new panel is its module, one line in the list and, for what it keeps, one
//! field here. Must not: draw, or decide anything for a panel.

use std::sync::LazyLock;

use fuxx_workspace::panel::PanelList;

use crate::activity_panel::ActivityPanel;
use crate::changes_panel::ChangesPanel;
use crate::files_panel::FilesPanel;
use crate::restore::SavedState;
use crate::right_sidebar_agents::AgentsPanel;
use crate::workspace::Workspace;
use crate::worktrees_panel::WorktreesPanel;

/// Files first: it stands in for a panel that isn't shown now.
static LIST: LazyLock<PanelList<Workspace>> = LazyLock::new(|| {
    PanelList::new(vec![
        crate::files_panel::panel(),
        crate::changes_panel::panel(),
        crate::worktrees_panel::panel(),
        crate::activity_panel::panel(),
        crate::right_sidebar_agents::panel(),
    ])
});

/// The panels, shared by every window's workspace.
pub(crate) fn panel_list() -> &'static PanelList<Workspace> {
    &LIST
}

/// What each panel keeps, shown or not.
pub(crate) struct Panels {
    pub(crate) files: FilesPanel,
    pub(crate) changes: ChangesPanel,
    pub(crate) worktrees: WorktreesPanel,
    pub(crate) activity: ActivityPanel,
    pub(crate) agents: AgentsPanel,
}

impl Panels {
    pub(crate) fn new() -> Self {
        Self {
            files: FilesPanel::new(),
            changes: ChangesPanel::new(),
            worktrees: WorktreesPanel::new(),
            activity: ActivityPanel::new(),
            agents: AgentsPanel::new(),
        }
    }

    /// Take what the panels save from the sessions file.
    pub(crate) fn load(&mut self, saved: &SavedState) {
        self.agents.scope =
            crate::agent_sessions::Scope::from_key(saved.right_sidebar_agents_scope.as_deref());
        self.changes.graph.fraction = crate::graph_panel::saved_fraction(saved.graph_fraction);
        self.worktrees.load(&saved.worktree_folds);
    }
}

#[cfg(test)]
#[path = "workspace_panels_tests.rs"]
mod tests;
