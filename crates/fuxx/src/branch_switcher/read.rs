//! What the popup knows of the repository: the reads, and the count of the files in each branch's way.
//!
//! Must not: show a step, or draw.

use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::sync::Arc;

use gpui::Context;

use fuxx_git::branch_list::{self, InWay, Mark, Row, Target};
use fuxx_git::branches::{self as branch_git, FetchMode, Snapshot};

use super::subject::Subject;
use super::{BranchSwitcher, BranchSwitcherEvent, Line, Step};

/// How many conflict counts run at once.
pub(super) const COUNTS_AT_ONCE: usize = 4;

/// The branches to count next: the rows on lines `view` (not the current branch, not the
/// heading or the typed name) not `asked` yet, top first, at most `room`.
pub(super) fn to_count(
    lines: &[Line],
    rows: &[Row],
    view: RangeInclusive<usize>,
    asked: &HashSet<String>,
    room: usize,
) -> Vec<Target> {
    lines
        .iter()
        .enumerate()
        .filter(|(at, _)| view.contains(at))
        .filter_map(|(_, line)| match line {
            Line::Row(i) => Some(&rows[*i]),
            Line::Heading(_) | Line::New(_) | Line::Typed(_) => None,
        })
        .filter(|r| r.mark != Mark::Current && !asked.contains(r.target.name()))
        .map(|r| r.target.clone())
        .take(room)
        .collect()
}

impl BranchSwitcher {
    /// Run `read` on the background executor; its answer lands in `got_snapshot` unless the
    /// switcher is gone by then. `first`: the read as it opens (the automatic fetch follows).
    pub(super) fn read_with(
        &mut self,
        read: impl FnOnce() -> Option<Snapshot> + Send + 'static,
        first: bool,
        cx: &mut Context<Self>,
    ) {
        let task = cx.background_executor().spawn(async move { read() });
        cx.spawn(async move |this, cx| {
            let snapshot = task.await;
            let _ = this.update(cx, |this, cx| this.got_snapshot(snapshot, first, cx));
        })
        .detach();
    }

    /// A read landed. None (the folder is no repo any more): the first read closes the
    /// switcher, a later one leaves the list as it was.
    pub(super) fn got_snapshot(
        &mut self,
        snapshot: Option<Snapshot>,
        first: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(snapshot) = snapshot else {
            if self.snapshot.is_none() {
                cx.emit(BranchSwitcherEvent::Cancel);
            }
            return;
        };
        let fetch = first && snapshot.has_origin;
        let renaming = self.rename.is_some();
        self.set_snapshot(snapshot);
        if renaming && self.rename.is_none() {
            // Its row is gone, and the box in it.
            cx.emit(BranchSwitcherEvent::Refocus);
        }
        self.check_name(cx);
        self.look_around(cx);
        // Not while git works on a choice (a count of the old read is counted again when it lands).
        if self.busy.is_none() && self.opening.is_none() {
            self.step_again(cx);
        }
        if fetch {
            self.start_fetch(FetchMode::Auto, cx);
        }
        // The counts start once the list is drawn (`render`): only rows in view are counted.
        cx.notify();
    }

    /// The step showing, from the new read: what comes along, what is in the way now. What it is about gone: the list.
    fn step_again(&mut self, cx: &mut Context<Self>) {
        let stays = match &self.step {
            Step::List => true,
            Step::Ask(ask) => return self.ask_again(ask.subject.clone(), cx),
            Step::Way(way) => return self.ask_again(way.subject.clone(), cx),
            Step::Tree(tree) => {
                // Made meanwhile, elsewhere: its row says who is there.
                let own = |s: &Subject| match s {
                    Subject::There(target) => self.local(target)?.worktree.clone(),
                    Subject::New { .. } => None,
                };
                tree.subject.stands(&self.rows) && (tree.there == own(&tree.subject).is_some())
            }
            Step::Delete(ask) => {
                let b = self.local(&Target::Local(ask.name.clone()));
                b.is_some_and(|b| b.commit == ask.commit)
            }
        };
        if !stays {
            self.step = Step::List;
        }
    }

    /// Show `snapshot`. Its branches are counted again (with a dirty tree) as they come into
    /// view: the counts of the branches still there stay shown until theirs land; a clean tree
    /// has none.
    pub(super) fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.generation += 1;
        self.dirty = Arc::new(snapshot.dirty.clone());
        if snapshot.dirty.is_empty() {
            self.conflicts.clear();
        } else {
            let names: HashSet<&str> = snapshot
                .local
                .iter()
                .map(|l| l.name.as_str())
                .chain(snapshot.origin.iter().map(|r| r.name.as_str()))
                .collect();
            self.conflicts
                .retain(|name, _| names.contains(name.as_str()));
        }
        self.snapshot = Some(snapshot);
        self.asked.clear();
        self.fresh.clear();
        if self.live {
            self.ahead.clear();
        }
        self.rebuild_rows();
        if let Some(target) = self.follow.take() {
            self.light_target(&target);
        }
        let there = |target: &Target| self.rows.iter().any(|r| r.target == *target);
        let menu = self.menu.take_if(|menu| !there(&menu.target));
        let rename = self.rename.take_if(|rename| !there(&rename.target));
        drop((menu, rename));
    }

    /// The rows and the list, from what is known now; the lit branch stays lit.
    pub(super) fn rebuild_rows(&mut self) {
        // By the rows it was lit among: a line only knows its row's place.
        let lit = self.lit_target();
        let Some(s) = &self.snapshot else {
            return;
        };
        self.rows = branch_list::rows(&s.head, &s.local, &s.origin, &s.pushed, &self.conflicts);
        self.relist(true, lit);
    }

    /// Whether counts may be wanted: live, a dirty tree, room for one, and a branch not yet
    /// asked for (whether it is in view is `count_conflicts`'s to find).
    pub(super) fn may_count(&self) -> bool {
        self.live
            && !self.dirty.is_empty()
            && self.counting < COUNTS_AT_ONCE
            && self
                .rows
                .iter()
                .any(|r| r.mark != Mark::Current && !self.asked.contains(r.target.name()))
    }

    /// The lines in view.
    pub(super) fn view(&self) -> RangeInclusive<usize> {
        let (by, view) = self.scrolled();
        self.heights.in_view(by, view)
    }

    /// Count the conflicts of the branches in view not asked for yet, until `COUNTS_AT_ONCE`
    /// run. Each answer, a scroll, a move or a new filter (each draws the list, see `render`)
    /// counts the rows come into view.
    pub(super) fn count_conflicts(&mut self, cx: &mut Context<Self>) {
        if !self.may_count() {
            return;
        }
        let Some(root) = self.snapshot.as_ref().map(|s| s.root.clone()) else {
            return;
        };
        let room = COUNTS_AT_ONCE - self.counting;
        for target in to_count(&self.lines, &self.rows, self.view(), &self.asked, room) {
            self.asked.insert(target.name().to_string());
            self.counting += 1;
            let (git, root, dirty) = (self.repo.git.clone(), root.clone(), self.dirty.clone());
            let generation = self.generation;
            let task = cx.background_executor().spawn(async move {
                let count = branch_git::changed(&git, &root, &target)
                    .map(|changed| branch_list::in_way(&dirty, &changed));
                (target, count)
            });
            cx.spawn(async move |this, cx| {
                let (target, count) = task.await;
                let _ = this.update(cx, |this, cx| this.counted(generation, target, count, cx));
            })
            .detach();
        }
    }

    /// A count landed: shown if it is of the current read; unknown (none) clears an older count.
    pub(super) fn counted(
        &mut self,
        generation: u64,
        target: Target,
        count: Option<InWay>,
        cx: &mut Context<Self>,
    ) {
        self.counting -= 1;
        if generation == self.generation {
            let name = target.name().to_string();
            let before = self.conflicts.get(&name).cloned();
            match count.clone() {
                Some(count) => {
                    self.fresh.insert(name.clone());
                    self.conflicts.insert(name, count)
                }
                None => {
                    self.fresh.remove(&name);
                    self.conflicts.remove(&name)
                }
            };
            if before != count {
                self.rebuild_rows();
            }
        }
        // Drawn again, the list counts the next rows in view (`render`).
        cx.notify();
    }

    /// Read the repo again (a seeded switcher shows its snapshot again, as a new read).
    pub(super) fn read_again(&mut self, cx: &mut Context<Self>) {
        if self.live {
            let (git, dir) = (self.repo.git.clone(), self.repo.dir.clone());
            self.read_with(move || branch_git::read(&git, &dir), false, cx);
        } else if let Some(snapshot) = self.snapshot.clone() {
            self.set_snapshot(snapshot);
        }
    }
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
