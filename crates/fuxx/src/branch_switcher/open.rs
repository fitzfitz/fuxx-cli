//! The popup in the window: who opens it, and what the window does when it is done.
//!
//! Must not: run git on the UI thread.

use fuxx_ui::components::popup;
use fuxx_workspace::overlay::Overlay;
use std::path::{Path, PathBuf};

use gpui::{AnyElement, App, Context, Entity, Focusable, Window, prelude::*};

use crate::workspace::Workspace;
use fuxx_base::paths::home_relative;
use fuxx_git::run::branch_at;
use fuxx_term::procs::ProgramState;
use fuxx_workspace::model::TabId;

use super::tree::Offers;
use super::{BranchSwitcher, BranchSwitcherEvent, RepoAt};
use crate::workspace_agent::ask_agent;
use crate::worktrees::{Opens, choices, first_choice};

/// Whether `folder` is inside the repo whose top folder is `root` (as git gives it, the real
/// path): by its path, or by its real one (a folder reached through a symlink, like macOS's
/// `/var` for `/private/var`).
pub(super) fn in_repo(folder: &Path, root: &Path) -> bool {
    folder.starts_with(root)
        || std::fs::canonicalize(folder).is_ok_and(|real| real.starts_with(root))
}

impl Overlay<Workspace> for Entity<BranchSwitcher> {
    fn render(
        ws: &mut Workspace,
        _: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<AnyElement> {
        let open = ws.overlay.get::<Self>()?.clone();
        // Read again with each frame the window draws: the words for who works where stay live.
        let live = ws.seats_now(open.read(cx).seats_asked(), cx);
        let offers = ws.worktree_offers(cx);
        open.update(cx, |popup, _| {
            popup.seats_are(live);
            popup.offers_are(offers);
        });
        Some(popup::top_centre(open).into_any_element())
    }
}

impl Workspace {
    /// Whether the open branch switcher is busy (git works on a choice in it). A switch can't
    /// be called back half way, so meanwhile nothing replaces the switcher: no opener (the
    /// row's branch, the status bar's, ⌘K's command) and no palette over it.
    pub(crate) fn branch_switcher_busy(&self, cx: &App) -> bool {
        self.overlay
            .get::<Entity<BranchSwitcher>>()
            .is_some_and(|switcher| switcher.read(cx).busy.is_some())
    }

    /// Open the branch switcher on terminal `terminal`'s repo: its folder as the sidebar finds
    /// it (as last looked up, else the one it started in). Nothing opens for an SSH terminal,
    /// one with no folder, no git on this Mac, or a folder with no branch (not a repo), nor
    /// while the open one is busy (`branch_switcher_busy`).
    pub(crate) fn open_branch_switcher(
        &mut self,
        terminal: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.branch_switcher_busy(cx) {
            return;
        }
        let Some(folder) = self.switchable_folder(terminal) else {
            return;
        };
        self.open_branch_switcher_in(folder, window, cx);
    }

    /// Open the branch switcher on the repo `folder` is in (a terminal's, as the sidebar finds
    /// it; or an agent tab's, from its box's branch chip). Nothing opens with no git on this
    /// Mac, nor while the open one is busy; the switcher itself says when `folder` is no repo.
    pub(crate) fn open_branch_switcher_in(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.branch_switcher_busy(cx) {
            return;
        }
        let Some(git) = self.places.git() else {
            return;
        };
        let label = home_relative(&folder, self.places.home.as_deref());
        let repo = RepoAt {
            git,
            dir: folder,
            label,
        };
        self.look_for_agents(cx);
        let (own, programs) = (cx.entity().downgrade(), self.running_programs());
        let switcher =
            cx.new(|cx| BranchSwitcher::new(repo, Vec::new(), window, cx).with_tabs(own, programs));
        self.show_branch_switcher(switcher, window, cx);
    }

    /// What the popup can open a worktree with; the agent used last is chosen.
    fn worktree_offers(&self, cx: &App) -> Offers {
        let agents = self.agent_rows(cx);
        let mut all = choices(&agents);
        all.retain(|(opens, _)| *opens != Opens::Nothing);
        let last = ask_agent(None, self.agents.last_provider());
        Offers {
            first: first_choice(&agents, last),
            all,
        }
    }

    /// The folder the branch switcher opens on for `terminal`: its folder as the sidebar finds
    /// it (as last looked up, else the one it started in), when the terminal is not an SSH one
    /// and the folder has a branch (is in a repo). ⌘K lists `Switch branch…` by the same rule.
    pub(crate) fn switchable_folder(&self, terminal: u64) -> Option<PathBuf> {
        let session = self.sessions.items().iter().find(|s| s.id == terminal)?;
        if session.ssh.is_some() {
            return None;
        }
        let folder = self
            .places
            .folder(terminal)
            .or(session.project.as_deref())?
            .to_path_buf();
        self.places.branch(&folder).is_some().then_some(folder)
    }

    /// Each local terminal that runs a program: its tab and what to call the program: the terminal's title, else the
    /// program's name, else `a program`. Which run in the popup's folder is told once it has looked round.
    fn running_programs(&self) -> Vec<(TabId, String)> {
        self.sessions
            .items()
            .iter()
            .filter(|s| s.ssh.is_none())
            .filter_map(|s| {
                let ProgramState::Running(name) = self.programs.state(s.id) else {
                    return None;
                };
                let label = match &s.title {
                    Some(title) if !title.is_empty() => title.to_string(),
                    _ if !name.is_empty() => name,
                    _ => "a program".to_string(),
                };
                Some((self.tab_of_terminal(s.id)?, label))
            })
            .collect()
    }

    /// Show `switcher` over the window, any other box closed first, with the keyboard.
    pub(crate) fn show_branch_switcher(
        &mut self,
        switcher: Entity<BranchSwitcher>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlay();
        cx.subscribe_in(&switcher, window, Self::on_branch_switcher_event)
            .detach();
        switcher.focus_handle(cx).focus(window, cx);
        self.overlay.open(switcher);
        cx.notify();
    }

    /// The switcher switched or was closed.
    fn on_branch_switcher_event(
        &mut self,
        switcher: &Entity<BranchSwitcher>,
        event: &BranchSwitcherEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A switcher already closed or replaced can still report losing focus: ignore it.
        if self.overlay.get() != Some(switcher) {
            return;
        }
        if let BranchSwitcherEvent::Refocus = event {
            switcher.focus_handle(cx).focus(window, cx);
            return;
        }
        if let BranchSwitcherEvent::Open(job) = event {
            let at = job.at.clone();
            let begun = self.run_worktree_job(job.clone(), window, cx);
            switcher.update(cx, |popup, cx| popup.opens(begun.then_some(at), cx));
            return;
        }
        self.overlay.close();
        self.focus_active(window, cx);
        if let BranchSwitcherEvent::Switched { root } = event {
            self.refresh_branches_in(root.clone(), cx);
        }
        if let BranchSwitcherEvent::GoTo(seat) = event {
            self.go_to_seat(seat, window, cx);
        }
        cx.notify();
    }

    /// After a switch in the repo at `root`: look the branch up again now in every terminal's
    /// folder inside it (as the 5 s refresh does: `branch_at` on the background executor, then
    /// `set_branch`), so the sidebar rows and the status bar show the new branch without
    /// waiting. Not over SSH (the folder is on another machine), not while the places are
    /// frozen (the screenshots).
    fn refresh_branches_in(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if self.places.frozen {
            return;
        }
        let Some(git) = self.places.git() else {
            return;
        };
        let mut folders: Vec<PathBuf> = Vec::new();
        for session in self.sessions.items().iter().filter(|s| s.ssh.is_none()) {
            if let Some(folder) = self.places.folder(session.id)
                && !folders.iter().any(|f| f == folder)
            {
                folders.push(folder.to_path_buf());
            }
        }
        // The agent tabs whose box shows a branch chip (their folders are local too).
        let views: Vec<_> = self.agents.all().map(|slot| slot.view.clone()).collect();
        let agent_folders: Vec<PathBuf> = views
            .iter()
            .map(|view| view.read(cx).folder().to_path_buf())
            .collect();
        if folders.is_empty() && views.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let (found, inside): (Vec<(PathBuf, Option<String>)>, Vec<bool>) = cx
                .background_executor()
                .spawn(async move {
                    let found = folders
                        .into_iter()
                        .filter(|folder| in_repo(folder, &root))
                        .map(|folder| {
                            let branch = branch_at(&git, &folder);
                            (folder, branch)
                        })
                        .collect();
                    let inside = agent_folders
                        .iter()
                        .map(|folder| in_repo(folder, &root))
                        .collect();
                    (found, inside)
                })
                .await;
            this.update(cx, |this, cx| {
                for (view, _) in views.iter().zip(&inside).filter(|(_, inside)| **inside) {
                    view.update(cx, |tab, cx| tab.branch_changed(cx));
                }
                let mut changed = false;
                for (folder, branch) in found {
                    changed |= this.places.set_branch(&folder, branch);
                }
                if changed {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
#[path = "open_tests.rs"]
mod tests;
