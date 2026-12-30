//! Who works where, and what may be done with each branch: read after the branches, off the UI thread, and kept live
//! while the popup is open.
//!
//! Must not: hold the list back, or draw.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use fuxx_git::branch_edit::held;
use fuxx_git::branches::merged;
use fuxx_workspace::model::TabId;
use gpui::{App, AppContext, Context, WeakEntity};

use super::act::{Facts, runs_here, there};
use super::{BranchSwitcher, Step, Wait};
use crate::workspace::Workspace;
use crate::worktrees::{Look, Making, Seat, look, seats_everywhere};

/// The window's tabs, as the popup asks for them.
pub(super) struct Tabs {
    pub own: WeakEntity<Workspace>,
    /// What this window's terminals run, by their tab, as it is called.
    pub programs: Vec<(TabId, String)>,
}

/// One look round the repository.
#[derive(Clone, Debug, Default)]
pub(super) struct Around {
    /// None: git gave no list.
    pub look: Option<Look>,
    /// `Look::seats` as they are now; none: closed since.
    pub live: Vec<Option<Seat>>,
    /// The worktree folders that aren't on the disk.
    pub gone: HashSet<PathBuf>,
    /// Those still being made.
    pub making: HashSet<PathBuf>,
}

impl Around {
    /// The seats as they are now, one closed since as it was.
    pub fn seats(&self) -> Vec<Seat> {
        let seats = self.look.iter().flat_map(|l| &l.seats);
        seats
            .enumerate()
            .map(|(i, was)| self.live.get(i).cloned().flatten().unwrap_or(was.clone()))
            .collect()
    }
}

/// `folders`: the worktrees the branches are checked out in. Off the UI thread.
pub(super) fn gather(
    git: &Path,
    root: &Path,
    folders: Vec<PathBuf>,
    seats: Vec<Seat>,
    making: &Making,
) -> (Around, Facts) {
    let look = look(git, root, seats, making);
    let base = look.as_ref().and_then(|l| l.base.clone());
    let facts = Facts {
        merged: (base.as_ref())
            .and_then(|base| merged(git, root, base))
            .unwrap_or_default(),
        held: held(git, root),
        base,
        ..Facts::default()
    };
    let making = making.among(&folders);
    let gone = folders.into_iter().filter(|at| !at.exists()).collect();
    let live = look.iter().flat_map(|l| l.seats.iter().cloned().map(Some));
    let around = Around {
        live: live.collect(),
        look,
        gone,
        making,
    };
    (around, facts)
}

impl BranchSwitcher {
    /// The tabs of `own`'s window and of every other one; `programs`: what this one's terminals run.
    pub(super) fn with_tabs(
        mut self,
        own: WeakEntity<Workspace>,
        programs: Vec<(TabId, String)>,
    ) -> Self {
        self.tabs = Some(Tabs { own, programs });
        self
    }

    /// The worktrees the branches of the current read are checked out in.
    pub(super) fn folders(&self) -> Vec<PathBuf> {
        let local = self.snapshot.iter().flat_map(|s| &s.local);
        local.filter_map(|b| b.worktree.clone()).collect()
    }

    /// Looks round for the current read; what an older look found stays shown meanwhile.
    pub(super) fn look_around(&mut self, cx: &mut Context<Self>) {
        let (Some(tabs), Some(s), true) = (&self.tabs, &self.snapshot, self.live) else {
            return;
        };
        let (own, git, root) = (tabs.own.clone(), self.repo.git.clone(), s.root.clone());
        let (folders, generation) = (self.folders(), self.generation);
        cx.spawn(async move |this, cx| {
            // Outside any update: every window's tabs are read.
            let now = |cx: &mut App| Some((seats_everywhere(&own.upgrade()?, cx), Making::now(cx)));
            let Some((seats, making)) = cx.update(now) else {
                return;
            };
            let pass =
                cx.background_spawn(async move { gather(&git, &root, folders, seats, &making) });
            let (around, facts) = pass.await;
            this.update(cx, |this, cx| {
                if generation == this.generation {
                    this.looked(around, facts, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The look for the current read landed: a choice that waited for it goes on.
    pub(super) fn looked(&mut self, around: Around, facts: Facts, cx: &mut Context<Self>) {
        self.around = around;
        self.facts = Some(facts);
        self.looked_at = self.generation;
        self.place_tabs();
        if let Some(wait) = self.waits.take() {
            self.idle(cx);
            match wait {
                Wait::Row(target, tree) => self.choose_target(&target, tree, cx),
                Wait::New(name, tree) => self.choose_new(name, tree, cx),
                Wait::Question(subject) => self.ask_again(subject, cx),
                Wait::Tree(subject) if subject.stands(&self.rows) => self.start_tree(subject, cx),
                Wait::Tree(_) => self.step = Step::List,
            }
        }
        self.count_ahead(cx);
        cx.notify();
    }

    /// Whether it looks round after a read.
    pub(super) fn looks_round(&self) -> bool {
        self.tabs.is_some() && self.live
    }

    /// Whether the look is of the current read.
    pub(super) fn knows_who(&self) -> bool {
        self.facts.is_some() && self.looked_at == self.generation
    }

    /// Keys and clicks wait for the look. False: it is here, or none will come.
    pub(super) fn waits_for_look(&mut self, wait: Wait) -> bool {
        if self.knows_who() || !self.looks_round() {
            return false;
        }
        self.busy = Some(super::switch::CHECKING.to_string());
        self.waits = Some(wait);
        true
    }

    /// The tabs as they are now (`Workspace::seats_now` of `seats_asked`).
    pub(super) fn seats_are(&mut self, live: Vec<Option<Seat>>) {
        if self.tabs.is_some() && live != self.around.live {
            self.around.live = live;
            self.place_tabs();
        }
    }

    /// The tabs the look found.
    pub(super) fn seats_asked(&self) -> &[Seat] {
        self.around.look.as_ref().map_or(&[], |l| &l.seats)
    }

    fn place_tabs(&mut self) {
        let folders = self.folders();
        let Around {
            look,
            live,
            gone,
            making,
        } = &self.around;
        if let Some(facts) = &mut self.facts {
            facts.at = there(folders.iter(), look.as_ref(), live, gone, making);
        }
    }

    /// What runs in this folder, for the question before a switch.
    pub(super) fn programs_here(&self) -> Vec<String> {
        let mut all = self.programs.clone();
        if let (Some(look), Some(s)) = (&self.around.look, &self.snapshot) {
            let programs = self.tabs.as_ref().map_or(&[][..], |t| &t.programs);
            all.extend(runs_here(&s.root, look, &self.around.live, programs));
        }
        all
    }
}
