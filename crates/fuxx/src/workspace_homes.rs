//! Which project each tab's folder belongs to when it is in a linked worktree (M11bm): the tabs stay in their project's
//! group, and their rows say the branch. Looked up once a folder (`Places::unknown_homes`): with the saved file at
//! launch, so no group jumps, else off the UI thread.
//!
//! Must not: change what a tab or a workspace remembers: a new tab still starts in the worktree.

use std::path::{Path, PathBuf};
use std::time::Instant;

use fuxx_git::worktrees::{Home, home_of};
use fuxx_workspace::model::groups::closed_after;
use fuxx_workspace::model::{Placed, WorkspaceId};
use gpui::Context;

use crate::agent_tab::tab_item::agent_of;
use crate::sidebar::SidebarRow;
use crate::workspace::Workspace;

fn homes_of(folders: Vec<PathBuf>) -> Vec<(PathBuf, Home)> {
    let found = folders.into_iter().map(|f| (home_of(&f), f));
    found.filter_map(|(home, f)| Some((f, home?))).collect()
}

impl Workspace {
    /// Where the row of workspace `ws` is: the agent tab in front's folder, else its terminal's as last found, else the
    /// one it remembers. None over SSH: the folder is on another machine.
    fn row_folder(&self, ws: WorkspaceId) -> Option<&Path> {
        let w = self.model.workspace(ws)?;
        let front = (self.model.pane(w.focused)).and_then(|p| self.model.tab(p.active));
        if let Some(agent) = front.and_then(|t| agent_of(t.data.as_ref())) {
            return Some(&agent.cwd);
        }
        if let Some(id) = self.named_terminal(ws) {
            let session = &self.sessions.items()[self.index_of(id)?];
            let found = self.places.folder(id).or(session.project.as_deref());
            return found.filter(|_| session.ssh.is_none());
        }
        match w.home.as_ref()? {
            Placed::Folder(folder) => Some(folder),
            Placed::Host(_) | Placed::Ungrouped => None,
        }
    }

    /// The branch the row of `ws` says: of the linked worktree it is in.
    pub(crate) fn worktree_branch(&self, ws: WorkspaceId) -> Option<&str> {
        let folder = self.row_folder(ws)?;
        self.places.home_in(folder)?;
        self.places.branch(folder)
    }

    /// The folders of the rows on screen that are in linked worktrees.
    pub(crate) fn worktree_rows(&self) -> Vec<PathBuf> {
        let rows = self.rows_in_view(Instant::now());
        let folders = rows.iter().filter_map(|row| match row {
            SidebarRow::Workspace(w) => self.row_folder(w.workspace),
            SidebarRow::Header(_) => None,
        });
        folders
            .filter(|folder| self.places.home_in(folder).is_some())
            .map(Path::to_path_buf)
            .collect()
    }

    /// Every folder a group or a row goes by.
    pub(crate) fn tab_folders(&self) -> Vec<PathBuf> {
        let local = self.sessions.items().iter().filter(|s| s.ssh.is_none());
        let mut folders: Vec<PathBuf> = local.filter_map(|s| s.project.clone()).collect();
        for w in self.model.workspaces() {
            let kept = [&w.home, &w.placed].into_iter().flatten();
            folders.extend(kept.filter_map(|placed| match placed {
                Placed::Folder(folder) => Some(folder.clone()),
                Placed::Host(_) | Placed::Ungrouped => None,
            }));
            folders.extend(self.row_folder(w.id).map(Path::to_path_buf));
        }
        folders
    }

    /// Looks the folders up at once: a launch, before the first frame.
    pub(crate) fn know_homes(&mut self) {
        let folders = self.tab_folders();
        let found = homes_of(self.places.unknown_homes(folders));
        self.learn_homes(found);
    }

    /// Looks up the folders first met now, off the UI thread, and groups again when one is in a worktree.
    pub(crate) fn look_up_homes(&mut self, cx: &mut Context<Self>) {
        let folders = self.tab_folders();
        let unknown = self.places.unknown_homes(folders);
        if unknown.is_empty() {
            return;
        }
        let looked = cx
            .background_executor()
            .spawn(async move { homes_of(unknown) });
        cx.spawn(async move |this, cx| {
            let found = looked.await;
            if found.is_empty() {
                return;
            }
            this.update(cx, |this, cx| {
                this.learn_homes(found);
                this.sync();
                // The workspace in front is seen, whatever its new group was.
                let front = this.model.focused_workspace();
                if let Some(key) = front.and_then(|ws| this.workspace_group(ws)) {
                    this.collapsed.retain(|c| *c != key);
                }
                this.save_soon(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Takes what was found, the closed groups with it. The caller groups again (`sync`).
    pub(crate) fn learn_homes(&mut self, found: Vec<(PathBuf, Home)>) {
        if found.is_empty() {
            return;
        }
        let before = self.sidebar_groups();
        self.places.learn_homes(found);
        let places = &self.places;
        let to = |key: &_| places.project_key(Clone::clone(key));
        self.collapsed = closed_after(&self.collapsed, &before, to);
    }

    /// Scenes: `folder` is a worktree of `main`, with `branch` checked out.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn worktree_for_shots(&mut self, folder: &str, main: &str, branch: &str) {
        let home = Home {
            main: main.into(),
            worktree: folder.into(),
        };
        self.learn_homes(vec![(folder.into(), home)]);
        self.places
            .set_branch(Path::new(folder), Some(branch.into()));
        self.sync();
    }
}
