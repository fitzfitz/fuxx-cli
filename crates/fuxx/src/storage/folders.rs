//! The folders an open workspace has (M11be): each terminal's current folder and each agent
//! tab's, that are on this Mac, for the Storage page's projects.

use std::path::PathBuf;

use gpui::App;

use crate::workspace::Workspace;

impl Workspace {
    /// Every terminal's current folder and every agent tab's folder that is a folder on this Mac
    /// (an SSH terminal's remote path isn't), once each, sorted.
    pub(crate) fn storage_folders(&self, cx: &App) -> Vec<PathBuf> {
        let terminals = self.programs.folders.values().cloned();
        let agents = (self.agents.slots().map(|(_, slot)| slot))
            .map(|slot| slot.view.read(cx).folder().to_path_buf());
        let mut all: Vec<PathBuf> = terminals.chain(agents).filter(|f| f.is_dir()).collect();
        all.sort();
        all.dedup();
        all
    }
}
