//! The question before a switch, and the switch.
//!
//! Must not: draw.

use std::path::PathBuf;

use gpui::Context;

use fuxx_git::branch_list::{self, InWay, Target};
use fuxx_git::branches::{self as branch_git};

use super::act::files;
use super::{Ask, BranchSwitcher, BranchSwitcherEvent, Step, Wait};

/// While the files in a branch's way are counted, or who works here is looked up.
pub(super) const CHECKING: &str = "Checking\u{2026}";
pub(super) const SWITCHING: &str = "Switching\u{2026}";

/// A line of the question, under what it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Fact {
    /// What runs in this folder.
    Runs(Vec<String>),
    /// So many uncommitted files come along.
    Carried(usize),
    /// So many commits are on no branch.
    Orphans(usize),
    /// So many files are in the way.
    InWay(usize),
}

impl Fact {
    pub(super) fn words(&self) -> String {
        match self {
            Fact::Runs(who) => match who.as_slice() {
                [one] => format!("{one} is running in this folder"),
                many => format!("{} programs are running in this folder", many.len()),
            },
            Fact::Carried(1) => "1 uncommitted file comes along".into(),
            Fact::Carried(n) => format!("{n} uncommitted files come along"),
            Fact::Orphans(1) => {
                "1 commit is on no branch: after switching only the reflog has it".into()
            }
            Fact::Orphans(n) => {
                format!("{n} commits are on no branch: after switching only the reflog has them")
            }
            Fact::InWay(n) => format!("{} in the way", files(*n)),
        }
    }
}

/// The question before a switch to `target`: with a conflict (a typed branch's) its count alone, and no Switch; else
/// what applies, `carried` = the dirty files the target doesn't change (all of them while its count is unknown: git has
/// the last word).
pub(super) fn question(
    target: Target,
    conflict: Option<usize>,
    programs: &[String],
    dirty: usize,
    orphans: usize,
) -> Ask {
    let conflict = conflict.unwrap_or(0);
    let mut facts = Vec::new();
    if conflict > 0 {
        facts.push(Fact::InWay(conflict));
    } else {
        facts.extend((!programs.is_empty()).then(|| Fact::Runs(programs.to_vec())));
        facts.extend((dirty > 0).then_some(Fact::Carried(dirty)));
        facts.extend((orphans > 0).then_some(Fact::Orphans(orphans)));
    }
    Ask {
        target,
        facts,
        can_switch: conflict == 0,
        typed: false,
    }
}

impl BranchSwitcher {
    /// `target`'s confirmation from the current read: at once with a clean tree, or with its
    /// count of this read; else (a dirty tree, its count not of this read) after counting it
    /// (`count_then_confirm`). A seeded switcher counts nothing: its seeded count, or unknown.
    pub(super) fn confirm_fresh(&mut self, target: Target, typed: bool, cx: &mut Context<Self>) {
        let question = Wait::Question {
            target: target.clone(),
            typed,
        };
        if self.waits_for_look(question) {
            return;
        }
        if self.dirty.is_empty() {
            self.confirm(target, Some(0), typed);
        } else if self.fresh.contains(target.name()) || !self.live {
            let count = self.conflicts.get(target.name()).cloned();
            self.apply_count(target, count, typed);
        } else {
            self.count_then_confirm(target, typed, cx);
        }
    }

    /// A known count for `target`: a row's conflict disables it and leaves the confirmation
    /// for the list; else (none, unknown, or a typed branch's) its confirmation.
    pub(super) fn apply_count(&mut self, target: Target, count: Option<InWay>, typed: bool) {
        match count {
            Some(files) if !files.is_empty() && !typed => {
                self.step = Step::List;
                self.rebuild_rows();
                self.relist(true);
            }
            count => self.confirm(target, count.map(|files| files.len()), typed),
        }
    }

    /// Show the confirmation of `target` (`question`).
    pub(super) fn confirm(&mut self, target: Target, conflict: Option<usize>, typed: bool) {
        let orphans = self.snapshot.as_ref().map_or(0, |s| s.orphans);
        let ask = question(
            target,
            conflict,
            &self.programs_here(),
            self.dirty.len(),
            orphans,
        );
        self.step = Step::Ask(Ask { typed, ..ask });
    }

    /// Count `target`'s conflict against this read's tree (busy meanwhile), then
    /// `counted_chosen`.
    pub(super) fn count_then_confirm(
        &mut self,
        target: Target,
        typed: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.snapshot.as_ref().map(|s| s.root.clone()) else {
            return;
        };
        self.busy = Some(CHECKING.to_string());
        let (git, dirty) = (self.repo.git.clone(), self.dirty.clone());
        let generation = self.generation;
        let task = cx.background_executor().spawn(async move {
            let count = branch_git::changed(&git, &root, &target)
                .map(|changed| branch_list::in_way(&dirty, &changed));
            (target, count)
        });
        cx.spawn(async move |this, cx| {
            let (target, count) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.counted_chosen(generation, target, typed, count, cx)
            });
        })
        .detach();
    }

    /// A chosen branch's count landed. Of an older read (one landed meanwhile): dropped, and
    /// the branch is looked at again on the new read (gone: back to the list). Of this read:
    /// kept, then a row's conflict disables it (the list stays); none, or unknown, opens its
    /// confirmation (git decides).
    pub(super) fn counted_chosen(
        &mut self,
        generation: u64,
        target: Target,
        typed: bool,
        count: Option<InWay>,
        cx: &mut Context<Self>,
    ) {
        self.idle(cx);
        if generation != self.generation {
            if self.listed(&target) {
                self.confirm_fresh(target, typed, cx);
            } else {
                self.step = Step::List;
            }
            cx.notify();
            return;
        }
        if let Some(n) = count.clone() {
            self.conflicts.insert(target.name().to_string(), n);
            self.fresh.insert(target.name().to_string());
            self.rebuild_rows();
            self.relist(true);
        }
        self.apply_count(target, count, typed);
        cx.notify();
    }

    /// The confirmation's Switch: `branch_git::switch` on the background executor (busy
    /// meanwhile); a seeded switcher's stub instead (`fail_switch`).
    pub(super) fn start_switch(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let Step::Ask(ask) = &self.step else {
            return;
        };
        if !ask.can_switch {
            return;
        }
        let Some(root) = self.snapshot.as_ref().map(|s| s.root.clone()) else {
            return;
        };
        let target = ask.target.clone();
        let job: Box<dyn FnOnce() -> Result<(), String> + Send> = if self.live {
            let (git, root) = (self.repo.git.clone(), root.clone());
            Box::new(move || branch_git::switch(&git, &root, &target))
        } else {
            let fail = self.fail_switch.clone();
            Box::new(move || fail.map_or(Ok(()), Err))
        };
        self.busy = Some(SWITCHING.to_string());
        let task = cx.background_executor().spawn(async move { job() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| this.switched(root, result, cx));
        })
        .detach();
        cx.notify();
    }

    /// git answered the switch: yes closes the panel (`Switched`); no goes back to the list
    /// with git's message under the box, and the list is read again (the tree may have changed
    /// since the counts, by the user or another program).
    pub(super) fn switched(
        &mut self,
        root: PathBuf,
        result: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(()) => {
                self.busy = None;
                self.refocus = false;
                cx.emit(BranchSwitcherEvent::Switched { root })
            }
            Err(message) => {
                self.idle(cx);
                self.step = Step::List;
                self.note = Some(message);
                self.read_again(cx);
            }
        }
        cx.notify();
    }

    /// git is done with a choice: keys and clicks work again, and the box gets the keyboard
    /// back if it lost it meanwhile (`Refocus`: the workspace focuses it).
    pub(super) fn idle(&mut self, cx: &mut Context<Self>) {
        self.busy = None;
        if std::mem::take(&mut self.refocus) {
            cx.emit(BranchSwitcherEvent::Refocus);
        }
    }
}

#[cfg(test)]
#[path = "switch_tests.rs"]
mod tests;
