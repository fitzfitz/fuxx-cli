//! A branch opened in a worktree: with what, and the job that does it.
//!
//! Must not: draw, or run git.

use std::path::{Path, PathBuf};

use fuxx_git::branch_list::Target;
use fuxx_git::worktrees::NotMade;
use gpui::Context;

use super::job::{Job, Start};
use super::{BranchSwitcher, BranchSwitcherEvent};
use crate::worktrees::Opens;

/// What a worktree can be opened with: the agents you have, then a terminal; and the one that is chosen unless you say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Offers {
    pub all: Vec<(Opens, String)>,
    pub first: Opens,
}

impl Default for Offers {
    fn default() -> Self {
        Self {
            all: vec![(Opens::Terminal, "Terminal".into())],
            first: Opens::Terminal,
        }
    }
}

impl BranchSwitcher {
    pub(super) fn offers_are(&mut self, offers: Offers) {
        self.offers = offers;
    }

    /// Opens `target`'s worktree, which is at `at`.
    pub(super) fn open_with(&mut self, target: Target, at: PathBuf, cx: &mut Context<Self>) {
        let Some((project, main)) = self.project() else {
            return;
        };
        cx.emit(BranchSwitcherEvent::Open(Job {
            project,
            main,
            branch: target.name().to_string(),
            start: Start::There,
            at,
            opens: self.offers.first,
        }));
    }

    /// The project as the Worktrees tab knows it, and its main folder; none: not looked round yet, or it has none (bare).
    fn project(&self) -> Option<(PathBuf, PathBuf)> {
        let look = self.around.look.as_ref()?;
        let main = look.listed.iter().find(|l| l.main)?;
        Some((look.home.clone(), main.path.clone()))
    }

    /// The window took the job on (`at`: the worktree's folder), or not: it is making another one.
    pub(super) fn opens(&mut self, at: Option<PathBuf>, cx: &mut Context<Self>) {
        if at.is_none() {
            self.note = Some("Another worktree is being made".into());
        }
        self.opening = at;
        cx.notify();
    }

    /// The worktree a job of this popup is on.
    pub(super) fn opening(&self) -> Option<&Path> {
        self.opening.as_deref()
    }

    /// The job came to nothing: `why`.
    pub(super) fn not_opened(&mut self, _: &NotMade, why: String, cx: &mut Context<Self>) {
        self.opening = None;
        self.note = Some(why);
        self.read_again(cx);
        cx.notify();
    }
}
