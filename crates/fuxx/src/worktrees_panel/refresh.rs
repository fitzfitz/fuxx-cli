//! Reading the project for the panel, only while it shows: one pass at a time, off the UI thread, one git after another,
//! each answer shown as it comes; then what each worktree takes on disk, one walk at a time.
//!
//! Must not: draw, or keep a pass going for a panel that is no longer looked at.

use std::path::PathBuf;
use std::time::Instant;

use fuxx_git::run::find_git;
use fuxx_git::worktrees::read;
use gpui::{App, AppContext, Context};

use super::rows::Known;
use super::{KEY, Sign};
use crate::workspace::Workspace;
use crate::worktrees::{Making, look, seats_everywhere};

impl Workspace {
    /// Brings the panel up to date where due (`WorktreesPanel::begin`). It follows Changes' root.
    pub(super) fn refresh_worktrees(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.panels.changes.repo_root() else {
            return;
        };
        let now = Instant::now();
        let seats = self.worktree_seats(None, cx);
        let ages = crate::sidebar::age_bucket(now, seats.iter().filter_map(|s| s.since));
        let signs = seats.into_iter().map(|s| Sign {
            tab: s.tab,
            pid: s.pid,
            folder: s.folder,
        });
        let panel = &mut self.panels.worktrees;
        if std::mem::replace(&mut panel.ages, ages) != ages {
            cx.notify();
        }
        panel.follow(&root);
        if let Some(pass) = panel.begin(now, signs.collect()) {
            self.read_worktrees(pass, root, cx);
        }
    }

    fn read_worktrees(&self, pass: u64, root: PathBuf, cx: &mut Context<Self>) {
        let own = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            let began = Instant::now();
            // Outside any update: every window's tabs are read.
            let now = |cx: &mut App| Some((seats_everywhere(&own.upgrade()?, cx), Making::now(cx)));
            let Some((seats, making)) = cx.update(now) else {
                return;
            };
            let pool = cx.background_executor().clone();
            let looked = pool.spawn(async move {
                let git = find_git()?;
                Some((Known::from(look(&git, &root, seats, &making)?), git))
            });
            let Some((known, git)) = looked.await else {
                let failed = |this: &mut Self, _: &mut Context<Self>| {
                    this.panels.worktrees.end(pass, false, began.elapsed());
                };
                own.update(cx, failed).ok();
                return;
            };
            let (listed, base) = (known.listed.clone(), known.base.clone());
            let shown = own.update(cx, |this, cx| {
                if this.panels.worktrees.list(pass, known) {
                    cx.notify();
                }
            });
            if shown.is_err() {
                return;
            }
            for at in listed {
                let (git, base, path) = (git.clone(), base.clone(), at.path.clone());
                let holds = pool.spawn(async move { read(&git, &at, base.as_ref()) });
                let holds = holds.await;
                let goes_on = own.update(cx, |this, cx| {
                    if this.panels.worktrees.hold(pass, path.clone(), holds) {
                        cx.notify();
                    }
                    if this.panels.worktrees.asks_again(&path) {
                        this.ask_delete(&path, cx);
                    }
                    this.panels.worktrees.pass == pass && this.right_panel_works(KEY, cx)
                });
                if !goes_on.unwrap_or(false) {
                    break;
                }
            }
            own.update(cx, |this, cx| {
                this.panels.worktrees.end(pass, true, began.elapsed());
                this.measure_worktrees(cx);
            })
            .ok();
        })
        .detach();
    }

    /// Measures the next worktree that needs it, then the one after.
    fn measure_worktrees(&mut self, cx: &mut Context<Self>) {
        if !self.right_panel_works(KEY, cx) || self.panels.worktrees.measuring {
            return;
        }
        let Some(path) = self.panels.worktrees.unmeasured(Instant::now()) else {
            return;
        };
        self.panels.worktrees.measuring = true;
        let walked = path.clone();
        let bytes = cx.background_spawn(async move { fuxx_base::disk::disk_usage(&walked) });
        cx.spawn(async move |this, cx| {
            let bytes = bytes.await;
            this.update(cx, |this, cx| {
                let panel = &mut this.panels.worktrees;
                panel.measuring = false;
                panel.measured(path, bytes, Instant::now());
                cx.notify();
                this.measure_worktrees(cx);
            })
            .ok();
        })
        .detach();
    }
}
