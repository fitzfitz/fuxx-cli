//! What the popup knows of the repository: the reads, and the count of the files in each branch's way.
//!
//! Must not: show a step, or draw.

use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::Context;

use crate::switcher::ROW_GAP;
use fuxx_git::branch_list::{self, InWay, Mark, Row, Target};
use fuxx_git::branches::{self as branch_git, FetchMode, Snapshot};
use fuxx_ui::components::pick_rows::ROW;
use fuxx_ui::components::pick_rows::list_max_height;

use super::{BranchSwitcher, BranchSwitcherEvent, Line, Step};

/// How many conflict counts run at once.
pub(super) const COUNTS_AT_ONCE: usize = 4;

/// The labels of the programs of `running` (folder as its real path, label) whose folder is in
/// the repo at `root` (git's real path): by path only, no file system.
pub(super) fn programs_under(running: &[(PathBuf, String)], root: &Path) -> Vec<String> {
    running
        .iter()
        .filter(|(folder, _)| folder.starts_with(root))
        .map(|(_, label)| label.clone())
        .collect()
}

/// `running` with each folder as its real path (a folder that can't be resolved stays as it
/// is). Touches the file system: not for the UI thread.
pub(super) fn resolved(running: Vec<(PathBuf, String)>) -> Vec<(PathBuf, String)> {
    running
        .into_iter()
        .map(|(folder, label)| (std::fs::canonicalize(&folder).unwrap_or(folder), label))
        .collect()
}

/// The lines in view before the list has been drawn: as many as fit in its tallest.
pub(super) fn unlaid_view() -> RangeInclusive<usize> {
    let fit = (list_max_height(f32::MAX) / (ROW + ROW_GAP)).ceil() as usize;
    0..=fit.saturating_sub(1)
}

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
            Line::OriginHeading | Line::Typed(_) => None,
        })
        .filter(|r| r.mark != Mark::Current && !asked.contains(r.target.name()))
        .map(|r| r.target.clone())
        .take(room)
        .collect()
}

impl BranchSwitcher {
    /// Name too the programs of `running` (folder, label) that run inside the repo. Their
    /// folders are resolved to real paths on the background executor; the ones inside the repo
    /// are known once that and the first read have both landed.
    pub fn with_running(self, running: Vec<(PathBuf, String)>, cx: &mut Context<Self>) -> Self {
        if running.is_empty() {
            return self;
        }
        let task = cx
            .background_executor()
            .spawn(async move { resolved(running) });
        cx.spawn(async move |this, cx| {
            let running = task.await;
            let _ = this.update(cx, |this, cx| {
                this.running = running;
                this.refresh_programs();
                cx.notify();
            });
        })
        .detach();
        self
    }

    /// The seeded programs, then those of `running` inside the repo as read.
    pub(super) fn refresh_programs(&mut self) {
        self.programs.truncate(self.seeded);
        if let Some(s) = &self.snapshot {
            self.programs.extend(programs_under(&self.running, &s.root));
        }
    }

    /// The programs running in this repo's terminals, for the confirmation's warning.
    pub(super) fn programs_here(&self) -> &[String] {
        &self.programs
    }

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
        self.set_snapshot(snapshot);
        // A confirmation showing is rebuilt from the new read (what comes along, commits on no
        // branch, a conflict now); not while git works on it (a switch, a count: a count of the
        // old read is counted again when it lands).
        if self.busy.is_none()
            && let Step::Confirm(c) = &self.step
        {
            let (target, typed) = (c.target.clone(), c.typed);
            if self.listed(&target) {
                self.confirm_fresh(target, typed, cx);
            } else {
                self.step = Step::List;
            }
        }
        if fetch {
            self.start_fetch(FetchMode::Auto, cx);
        }
        // The counts start once the list is drawn (`render`): only rows in view are counted.
        cx.notify();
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
        self.refresh_programs();
        self.asked.clear();
        self.fresh.clear();
        self.rebuild_rows();
        self.relist(true);
    }

    pub(super) fn rebuild_rows(&mut self) {
        let Some(s) = &self.snapshot else {
            return;
        };
        self.rows = branch_list::rows(&s.head, &s.local, &s.origin, &s.pushed, &self.conflicts);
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

    /// The lines in view at the last draw (`unlaid_view` before the first).
    pub(super) fn view(&self) -> RangeInclusive<usize> {
        match self.scroll.bounds_for_item(0) {
            Some(_) => self.scroll.top_item()..=self.scroll.bottom_item(),
            None => unlaid_view(),
        }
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
                self.relist(true);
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
