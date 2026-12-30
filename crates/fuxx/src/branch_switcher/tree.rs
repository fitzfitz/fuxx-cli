//! A branch opened in a worktree: with what, and the job that does it.
//!
//! Must not: draw, or run git.

use std::path::{Path, PathBuf};

use fuxx_git::branch_list::Target;
use fuxx_git::branch_name::{BadName, bad_branch};
use fuxx_git::worktrees::{FOLDER, NotMade, spot};
use fuxx_ui::components::list;
use gpui::{AppContext, Context};

use super::job::{Job, Start};
use super::subject::Subject;
use super::switch::{CHECKING, CREATING};
use super::{BranchSwitcher, BranchSwitcherEvent, Step, Wait};
use crate::worktrees::Opens;

const NO_PROJECT: &str = "No worktree can be made here";
const TAKEN: &str = "That folder was taken meanwhile: here is the next free one";

/// A branch in a worktree: which folder, and what opens in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tree {
    pub subject: Subject,
    pub at: PathBuf,
    /// The worktree is there: nothing is made.
    pub there: bool,
    pub opens: Opens,
}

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

    /// The step for `target`, whose worktree is at `at`.
    pub(super) fn ask_with_what(&mut self, target: Target, at: PathBuf) {
        self.step = Step::Tree(Tree {
            subject: Subject::There(target),
            at,
            there: true,
            opens: self.offers.first,
        });
    }

    /// The step for a worktree to be made on `subject`, once its folder is found.
    pub(super) fn start_tree(&mut self, subject: Subject, cx: &mut Context<Self>) {
        if self.waits_for_look(Wait::Tree(subject.clone())) {
            return;
        }
        self.note = None;
        self.find_spot(subject, None, cx);
        cx.notify();
    }

    /// Looks for the folder (busy meanwhile). `again`: with what it was to be opened, its folder having been taken.
    fn find_spot(&mut self, subject: Subject, again: Option<Opens>, cx: &mut Context<Self>) {
        if !self.live {
            let root = self.snapshot.as_ref().map(|s| s.root.clone());
            let at = root.map(|root| root.join(FOLDER).join(subject.name()));
            return self.spotted(subject, again, None, at, cx);
        }
        let Some((_, main)) = self.project() else {
            return self.refuse(NO_PROJECT.into());
        };
        self.busy = Some(CHECKING.into());
        let git = self.repo.git.clone();
        let task = cx.background_spawn(async move {
            let name = subject.name();
            let bad = match &subject {
                Subject::New { .. } => bad_branch(&git, &main, name, &[]),
                Subject::There(_) => None,
            };
            let at = spot(&git, &main, name);
            (subject, bad, at)
        });
        cx.spawn(async move |this, cx| {
            let (subject, bad, at) = task.await;
            this.update(cx, |this, cx| {
                this.idle(cx);
                this.spotted(subject, again, bad, at, cx)
            })
            .ok();
        })
        .detach();
    }

    fn spotted(
        &mut self,
        subject: Subject,
        again: Option<Opens>,
        bad: Option<BadName>,
        at: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        if let Subject::New { name, .. } = &subject {
            self.checked = Some((name.clone(), bad.is_none()));
        }
        if bad.is_some() || !subject.stands(&self.rows) {
            self.step = Step::List;
            return;
        }
        let Some(at) = at else {
            return self.refuse("git gave no answer".into());
        };
        if again.is_some() {
            self.refuse(TAKEN.into());
        }
        self.step = Step::Tree(Tree {
            subject,
            at,
            there: false,
            opens: again.unwrap_or(self.offers.first),
        });
    }

    /// ← → : the one before or after in "Open with", round the ends.
    pub(super) fn turn(&mut self, by: i32, cx: &mut Context<Self>) {
        let all = &self.offers.all;
        let Step::Tree(tree) = &self.step else {
            return;
        };
        let now = all.iter().position(|(opens, _)| *opens == tree.opens);
        if let Some(to) = list::step(now, all.len(), by, &list::WRAP) {
            self.open_it_with(all[to].0, cx);
        }
    }

    pub(super) fn open_it_with(&mut self, opens: Opens, cx: &mut Context<Self>) {
        if self.busy.is_some() || self.opening.is_some() {
            return;
        }
        if let Step::Tree(tree) = &mut self.step {
            tree.opens = opens;
            cx.notify();
        }
    }

    /// The step's Open: the window does it, and the popup stays until that is done.
    pub(super) fn open_tree(&mut self, cx: &mut Context<Self>) {
        let Step::Tree(tree) = &self.step else {
            return;
        };
        if self.busy.is_some() || self.opening.is_some() {
            return;
        }
        let tree = tree.clone();
        self.note = None;
        cx.notify();
        if !self.live {
            self.opening = Some(tree.at);
            return;
        }
        let Some((project, main)) = self.project() else {
            return self.refuse(NO_PROJECT.into());
        };
        let start = match &tree.subject {
            _ if tree.there => Start::There,
            Subject::New { from, .. } => Start::New { from: from.full() },
            Subject::There(Target::Local(_)) => Start::Local,
            Subject::There(Target::Origin(_)) => Start::Origin,
        };
        cx.emit(BranchSwitcherEvent::Open(Job {
            project,
            main,
            branch: tree.subject.name().to_string(),
            start,
            at: tree.at,
            opens: tree.opens,
        }));
    }

    /// What is being done, as a step says it.
    pub(super) fn doing(&self) -> Option<String> {
        let made = matches!(&self.step, Step::Tree(tree) if !tree.there);
        let creating = self
            .opening
            .as_ref()
            .filter(|_| made)
            .map(|_| CREATING.to_string());
        self.busy.clone().or(creating)
    }

    /// The project as the Worktrees tab knows it, and its main folder; none: not looked round yet, or it has none (bare).
    pub(super) fn project(&self) -> Option<(PathBuf, PathBuf)> {
        let look = self.around.look.as_ref()?;
        let main = look.listed.iter().find(|l| l.main)?;
        Some((look.home.clone(), main.path.clone()))
    }

    /// The window took the job on (`at`: the worktree's folder), or not: it is making another one.
    pub(super) fn opens(&mut self, at: Option<PathBuf>, cx: &mut Context<Self>) {
        if at.is_none() {
            self.refuse("Another worktree is being made".into());
        }
        self.opening = at;
        cx.notify();
    }

    /// The worktree a job of this popup is on.
    pub(super) fn opening(&self) -> Option<&Path> {
        self.opening.as_deref()
    }

    /// The job came to nothing: `why`. Its folder taken meanwhile: the step shows the next free one.
    pub(super) fn not_opened(&mut self, no: &NotMade, why: String, cx: &mut Context<Self>) {
        self.opening = None;
        self.refuse(why);
        let taken = matches!(no, NotMade::Name(BadName::Folder | BadName::Inside(_)));
        if let Step::Tree(tree) = self.step.clone()
            && taken
        {
            self.find_spot(tree.subject, Some(tree.opens), cx);
        }
        self.read_again(cx);
        cx.notify();
    }
}

#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;
