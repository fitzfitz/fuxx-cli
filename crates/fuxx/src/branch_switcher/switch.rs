//! The question before a switch, or the files in its way, and the switch: to a branch that is there, or to a new one.
//!
//! Must not: draw.

use std::path::PathBuf;

use gpui::{Context, point, px};

use fuxx_git::branch_edit::create;
use fuxx_git::branch_list::{self, InWay, Target};
use fuxx_git::branch_name::{BadName, bad_branch};
use fuxx_git::branches::{self as branch_git};

use super::edit::not_done;
use super::subject::{Stem, Subject};
use super::{BranchSwitcher, BranchSwitcherEvent, Step, Wait};

/// While the files in a branch's way are counted, or who works here is looked up.
pub(super) const CHECKING: &str = "Checking\u{2026}";
const SWITCHING: &str = "Switching\u{2026}";
pub(super) const CREATING: &str = "Creating\u{2026}";

/// The question before a switch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Ask {
    pub subject: Subject,
    pub facts: Vec<Fact>,
}

/// The files a switch to it would write over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Way {
    pub subject: Subject,
    pub files: InWay,
}

/// A line of the question, under what it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Fact {
    /// It is made, starting there.
    New(String),
    /// What runs in this folder.
    Runs(Vec<String>),
    /// So many uncommitted files come along.
    Carried(usize),
    /// So many commits are on no branch.
    Orphans(usize),
}

impl Fact {
    pub(super) fn words(&self) -> String {
        match self {
            Fact::New(from) => format!("A new branch, from {from}"),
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
        }
    }
}

/// The question before a switch to `subject`: what applies. `dirty`: the files that come along; `orphans`: the commits on
/// no branch, which a new branch where you are keeps.
pub(super) fn question(subject: Subject, programs: &[String], dirty: usize, orphans: usize) -> Ask {
    let (new, keeps) = match &subject {
        Subject::New { from, .. } => {
            let here = matches!(from, Stem::Here { .. });
            (Some(Fact::New(from.name().to_string())), here)
        }
        Subject::There(_) => (None, false),
    };
    let runs = (!programs.is_empty()).then(|| Fact::Runs(programs.to_vec()));
    let carried = (dirty > 0).then_some(Fact::Carried(dirty));
    let orphans = (orphans > 0 && !keeps).then_some(Fact::Orphans(orphans));
    let all = [new, runs, carried, orphans];
    Ask {
        subject,
        facts: all.into_iter().flatten().collect(),
    }
}

impl BranchSwitcher {
    /// The question about `subject`, or the files in its way, from the current read: at once where nothing has to be
    /// asked of git first, else after that. A seeded popup asks nothing: its seeded count.
    pub(super) fn confirm_fresh(&mut self, subject: Subject, cx: &mut Context<Self>) {
        if self.waits_for_look(Wait::Question(subject.clone())) {
            return;
        }
        let counts = subject.counts().filter(|_| !self.dirty.is_empty());
        let fresh = |t: &Target| self.fresh.contains(t.name());
        let known = counts.as_ref().is_none_or(fresh) && self.name_checked(&subject);
        if self.live && !known {
            return self.look_into(subject, counts, cx);
        }
        let files = counts.and_then(|t| self.conflicts.get(t.name()).cloned());
        self.ask(subject, files.unwrap_or_default());
    }

    /// Shows the question, or the files in the way.
    fn ask(&mut self, subject: Subject, files: InWay) {
        self.step = if files.is_empty() {
            let orphans = self.snapshot.as_ref().map_or(0, |s| s.orphans);
            let programs = self.programs_here();
            Step::Ask(question(subject, &programs, self.dirty.len(), orphans))
        } else {
            self.way_scroll = Default::default();
            Step::Way(Way { subject, files })
        };
    }

    /// Asks git whether it takes a new branch's name, and which files are in the way of `counts` (busy meanwhile), then
    /// `looked_into`.
    fn look_into(&mut self, subject: Subject, counts: Option<Target>, cx: &mut Context<Self>) {
        let Some(root) = self.snapshot.as_ref().map(|s| s.root.clone()) else {
            return;
        };
        self.busy = Some(CHECKING.to_string());
        let (git, dirty) = (self.repo.git.clone(), self.dirty.clone());
        let generation = self.generation;
        let task = cx.background_executor().spawn(async move {
            let bad = match &subject {
                Subject::New { name, .. } => bad_branch(&git, &root, name, &[]),
                Subject::There(_) => None,
            };
            let changed = counts.and_then(|target| branch_git::changed(&git, &root, &target));
            let files = changed.map(|changed| branch_list::in_way(&dirty, &changed));
            (subject, bad, files)
        });
        cx.spawn(async move |this, cx| {
            let (subject, bad, files) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.looked_into(generation, subject, bad, files, cx)
            });
        })
        .detach();
    }

    /// git's answers landed. A bad name: back to its line, which says so. Of an older read (one landed meanwhile): asked
    /// again on the new one (its branch gone: back to the list). Else the count is kept, and `ask`; unknown, git decides.
    pub(super) fn looked_into(
        &mut self,
        generation: u64,
        subject: Subject,
        bad: Option<BadName>,
        files: Option<InWay>,
        cx: &mut Context<Self>,
    ) {
        self.idle(cx);
        cx.notify();
        if let Subject::New { name, .. } = &subject {
            self.checked = Some((name.clone(), bad.is_none()));
        }
        if bad.is_some() {
            self.step = Step::List;
            return;
        }
        if generation != self.generation {
            return self.ask_again(subject, cx);
        }
        if let (Some(files), Some(target)) = (&files, subject.counts()) {
            let name = target.name().to_string();
            self.fresh.insert(name.clone());
            self.conflicts.insert(name, files.clone());
            self.rebuild_rows();
        }
        self.ask(subject, files.unwrap_or_default());
    }

    /// `confirm_fresh` on a read that landed since; what it is about gone: the list.
    pub(super) fn ask_again(&mut self, subject: Subject, cx: &mut Context<Self>) {
        match subject.stands(&self.rows) {
            true => self.confirm_fresh(subject, cx),
            false => self.step = Step::List,
        }
    }

    /// The question's Switch or Create, on the background executor (busy meanwhile); a seeded popup's stub instead
    /// (`fail_switch`).
    pub(super) fn start_switch(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let Step::Ask(ask) = &self.step else {
            return;
        };
        let Some(root) = self.snapshot.as_ref().map(|s| s.root.clone()) else {
            return;
        };
        let subject = ask.subject.clone();
        let doing = match subject {
            Subject::There(_) => SWITCHING,
            Subject::New { .. } => CREATING,
        };
        let job: Box<dyn FnOnce() -> Result<(), String> + Send> = if self.live {
            let (git, root, main) = (self.repo.git.clone(), root.clone(), self.main_name());
            Box::new(move || match &subject {
                Subject::There(target) => branch_git::switch(&git, &root, target),
                Subject::New { name, from } => {
                    create(&git, &root, name, &from.full()).map_err(|no| not_done(&no, name, &main))
                }
            })
        } else {
            let fail = self.fail_switch.clone();
            Box::new(move || fail.map_or(Ok(()), Err))
        };
        self.busy = Some(doing.to_string());
        let task = cx.background_executor().spawn(async move { job() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| this.switched(root, result, cx));
        })
        .detach();
        cx.notify();
    }

    /// git answered the switch: yes closes the panel (`Switched`); no goes back to the list
    /// with git's message in the foot, and the list is read again (the tree may have changed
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
                self.refuse(message);
                self.read_again(cx);
            }
        }
        cx.notify();
    }

    /// ↑ ↓ scroll the files in the way.
    pub(super) fn scroll_way(&mut self, delta: i32, cx: &mut Context<Self>) {
        let most = self.way_scroll.max_offset().y;
        let to = self.way_scroll.offset().y - px(super::step_view::FILE * delta as f32);
        let to = to.clamp(-most, px(0.0));
        self.way_scroll.set_offset(point(px(0.0), to));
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
