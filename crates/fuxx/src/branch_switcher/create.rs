//! A new branch, named in the box: where it starts, and why its name can't be.
//!
//! Must not: draw, or make anything (`switch.rs` and `job.rs` do, once it was asked).

use fuxx_git::branch_list::Head;
use fuxx_git::branch_name::{BadName, bad_branch, clash};
use gpui::{AppContext, Context};

use super::subject::{Stem, Subject, stems};
use super::{BranchSwitcher, Line, Wait};
use crate::worktrees_panel::bad_name;

impl BranchSwitcher {
    /// Whether there is a commit a new branch can start from.
    pub(super) fn has_commit(&self) -> bool {
        let head = self.snapshot.as_ref().map(|s| &s.head);
        head.is_some_and(|head| !matches!(head, Head::Unborn(_)))
    }

    /// Where a new branch may start; none too while the default branch isn't known yet.
    pub(super) fn stems(&self) -> Vec<Stem> {
        let known = self.facts.is_some() || !self.looks_round();
        let Some(s) = self.snapshot.as_ref().filter(|_| known) else {
            return Vec::new();
        };
        stems(&s.head, self.facts.as_ref().and_then(|f| f.base.as_ref()))
    }

    /// Where it starts.
    pub(super) fn stem(&self) -> Option<Stem> {
        let mut all = self.stems();
        match self.from_here {
            true => all.pop(),
            false => all.into_iter().next(),
        }
    }

    /// ⇥: the other place to start.
    pub(super) fn flip(&mut self, cx: &mut Context<Self>) {
        self.start_at(!self.from_here, cx);
    }

    pub(super) fn start_at(&mut self, here: bool, cx: &mut Context<Self>) {
        if self.on_list() && self.stems().len() > 1 {
            self.from_here = here;
            cx.notify();
        }
    }

    pub(super) fn branch_names(&self) -> Vec<String> {
        let local = self.snapshot.iter().flat_map(|s| &s.local);
        local.map(|b| b.name.clone()).collect()
    }

    /// Why no branch can be called `name`, as far as is known.
    pub(super) fn bad_new(&self, name: &str) -> Option<String> {
        let refused = || self.checked.as_ref() == Some(&(name.to_string(), false));
        let bad = clash(name, &self.branch_names()).or(refused().then_some(BadName::Refused));
        bad.map(|bad| bad_name(&bad, name))
    }

    /// Whether git was asked about its name, if it is a new one.
    pub(super) fn name_checked(&self, subject: &Subject) -> bool {
        let asked = |name: &String| self.checked.as_ref().is_some_and(|(n, _)| n == name);
        !matches!(subject, Subject::New { name, .. } if !asked(name))
    }

    /// Asks git whether it takes the name in the box, where a line offers to make it.
    pub(super) fn check_name(&mut self, cx: &mut Context<Self>) {
        let offered = self.lines.iter().find_map(|line| match line {
            Line::New(name) => Some(name.clone()),
            _ => None,
        });
        let Some(name) = offered.filter(|_| self.live) else {
            return;
        };
        let Some(root) = self.snapshot.as_ref().map(|s| s.root.clone()) else {
            return;
        };
        if self.checked.as_ref().is_some_and(|(n, _)| *n == name) {
            return;
        }
        let git = self.repo.git.clone();
        let task = cx.background_spawn(async move {
            let good = bad_branch(&git, &root, &name, &[]).is_none();
            (name, good)
        });
        cx.spawn(async move |this, cx| {
            let answer = task.await;
            this.update(cx, |this, cx| {
                // Of an older text: nobody asks any more.
                let same = |line: &Line| matches!(line, Line::New(name) if *name == answer.0);
                if this.lines.iter().any(same) {
                    this.checked = Some(answer);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Enter on its line: the question; `tree`: the worktree it is made in. A bad name does nothing.
    pub(super) fn choose_new(&mut self, name: String, tree: bool, cx: &mut Context<Self>) {
        if self.bad_new(&name).is_some() || self.waits_for_look(Wait::New(name.clone(), tree)) {
            return;
        }
        let Some(from) = self.stem() else {
            return;
        };
        let subject = Subject::New { name, from };
        match tree {
            true => self.start_tree(subject, cx),
            false => self.confirm_fresh(subject, cx),
        }
    }
}

#[cfg(test)]
#[path = "create_tests.rs"]
mod tests;
