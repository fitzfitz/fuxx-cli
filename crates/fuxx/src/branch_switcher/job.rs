//! A branch opened in a worktree: made first where it has none, off the UI thread, then an agent or a terminal in it. The
//! window owns it, so it goes on with the popup closed, and its tab opens when it is there.
//!
//! Must not: draw, or make a worktree but through `fuxx_git::worktrees::make_on`.

use std::path::PathBuf;

use fuxx_git::run::find_git;
use fuxx_git::worktrees::{Home, Made, NotMade, On, home_of, make_on};
use fuxx_workspace::model::PaneId;
use gpui::{AppContext, AsyncApp, Context, Entity, Window};

use super::BranchSwitcher;
use crate::workspace::Workspace;
use crate::worktrees::{Making, Opens};
use crate::worktrees_panel::not_made;

/// The branch it is on.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // Task 6 (M11bp) makes the first three.
pub(crate) enum Start {
    /// A new one, from this whole ref (or HEAD).
    New {
        from: String,
    },
    Local,
    /// Origin's: a local one that tracks it is made with it.
    Origin,
    /// It has its worktree: only opened.
    There,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Job {
    /// The project, as the Worktrees tab knows it (`Look::home`).
    pub project: PathBuf,
    /// Its main folder, where git is asked.
    pub main: PathBuf,
    pub branch: String,
    pub start: Start,
    /// The worktree's folder.
    pub at: PathBuf,
    pub opens: Opens,
}

/// What git made, where it made anything, and what the tab's group goes by.
type There = (Option<Made>, Option<Home>);

/// Off the UI thread.
fn run(job: &Job) -> Result<There, NotMade> {
    let name = job.branch.as_str();
    let on = match &job.start {
        Start::There => return Ok((None, home_of(&job.at))),
        Start::New { from } => On::New { name, from },
        Start::Local => On::Local(name),
        Start::Origin => On::Origin(name),
    };
    let git = find_git().ok_or_else(|| NotMade::Git("git isn't installed".into()))?;
    let made = make_on(&git, &job.main, &on, &job.at)?;
    let home = home_of(&made.at.path);
    Ok((Some(made), home))
}

impl Workspace {
    /// Begins `job`; its tab opens in the pane that has the focus now. False: this window is making another worktree.
    pub(crate) fn run_worktree_job(
        &mut self,
        job: Job,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let makes = job.start != Start::There;
        if makes {
            if !self.panels.worktrees.begin_job(&job.branch) {
                return false;
            }
            Making::begin(job.at.clone(), cx);
        }
        let pane = self.model.focused_pane();
        let asked = job.clone();
        let done = cx.background_spawn(async move { run(&asked) });
        cx.spawn_in(window, async move |this, cx| {
            let done = done.await;
            if makes {
                // For the other windows too, should this one be gone.
                AsyncApp::update(cx, |cx| Making::end(&job.at, cx));
            }
            let over = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.worktree_job_over(&job, done, pane, window, cx)
            };
            this.update_in(cx, over).ok();
        })
        .detach();
        cx.notify();
        true
    }

    fn worktree_job_over(
        &mut self,
        job: &Job,
        done: Result<There, NotMade>,
        pane: Option<PaneId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let popup = self.overlay.get::<Entity<BranchSwitcher>>().cloned();
        let popup = popup.filter(|p| p.read(cx).opening() == Some(job.at.as_path()));
        let panel = &mut self.panels.worktrees;
        match done {
            Ok((made, home)) => {
                if let Some(made) = &made {
                    panel.end_job(&job.project, &job.branch, Ok(made), false);
                }
                if popup.is_some() {
                    self.overlay.close();
                }
                let path = made.map_or_else(|| job.at.clone(), |made| made.at.path);
                self.open_in_worktree(job.opens, path, home, pane, window, cx);
            }
            Err(no) => {
                panel.end_job(&job.project, &job.branch, Err(&no), popup.is_some());
                if let Some(popup) = popup {
                    let why = not_made(&no, &job.branch);
                    popup.update(cx, |popup, cx| popup.not_opened(&no, why, cx));
                }
            }
        }
        self.refresh_shown_worktrees(cx);
        cx.notify();
    }
}
