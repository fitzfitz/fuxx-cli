//! Asking about a delete, and running those answered: off the UI thread, one at a time, whichever panel shows.
//!
//! Must not: delete anything but through `fuxx_git::worktrees::remove`, or let one go on what was seen before the click.

use std::path::Path;

use fuxx_git::run::find_git;
use fuxx_git::worktrees::{Block, Refused, remove};
use gpui::{App, Context};

use super::KEY;
use super::delete::{clean_up, live};
use super::rows::Known;
use crate::workspace::Workspace;
use crate::worktrees::{Making, look, seats_everywhere};

impl Workspace {
    /// Asks about the worktree at `path`, or says what stands in the way.
    pub(super) fn ask_delete(&mut self, path: &Path, cx: &mut Context<Self>) {
        let sections = self.worktrees_now(cx);
        let mut rows = sections.iter().flat_map(|s| &s.rows);
        if let Some(row) = rows.find(|r| r.path == path) {
            self.panels.worktrees.ask(row);
            cx.notify();
        }
    }

    pub(super) fn ask_clean_up(&mut self, cx: &mut Context<Self>) {
        let sections = self.worktrees_now(cx);
        let panel = &mut self.panels.worktrees;
        let listed = panel.known.as_ref().map_or(&[][..], |k| &k.listed);
        panel.question = clean_up(&sections, listed);
        cx.notify();
    }

    pub(super) fn close_question(&mut self, cx: &mut Context<Self>) {
        self.panels.worktrees.question = None;
        cx.notify();
    }

    /// The question's Delete.
    pub(super) fn delete_asked(&mut self, cx: &mut Context<Self>) {
        self.panels.worktrees.go();
        self.delete_next(cx);
        cx.notify();
    }

    /// Show the changes: its row open, with every file.
    pub(super) fn show_worktree_files(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.panels.worktrees.show_files(path);
        self.save_soon(cx);
        cx.notify();
    }

    /// Lets the next one go, then the one after.
    fn delete_next(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.panels.worktrees.next_job() else {
            return;
        };
        let own = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            // Outside any update: every window's tabs are read, as they are now.
            let now = |cx: &mut App| Some((seats_everywhere(&own.upgrade()?, cx), Making::now(cx)));
            let Some((seats, making)) = cx.update(now) else {
                return;
            };
            let at = job.clone();
            let gone = cx.background_executor().spawn(async move {
                let git = find_git().ok_or_else(|| Refused::Git("git isn't installed".into()))?;
                let now = Known::from(
                    look(&git, &at.project, seats, &making)
                        .ok_or(Refused::Blocked(Block::Unread))?,
                );
                remove(&git, &at.project, &at.asked, at.said, &|l| {
                    live(&now, l, at.many)
                })
            });
            let gone = gone.await;
            own.update(cx, |this, cx| {
                this.panels.worktrees.ended(&job, gone);
                if this.right_panel_works(KEY, cx) {
                    this.refresh_worktrees(cx);
                }
                this.delete_next(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
