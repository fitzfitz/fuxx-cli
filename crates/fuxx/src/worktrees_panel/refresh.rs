//! Reading the project for the panel, only while it shows: one pass at a time, off the UI thread, one git after another,
//! each answer shown as it comes; then what each worktree takes on disk, one walk at a time.
//!
//! Must not: draw, or keep a pass going for a panel that is no longer looked at.

use std::path::{Path, PathBuf};
use std::time::Instant;

use fuxx_base::proc::alive;
use fuxx_git::run::find_git;
use fuxx_git::worktrees::{Listing, base, list, read};
use fuxx_term::process_cwd::process_cwd;
use fuxx_term::procs::ps_table;
use gpui::{App, AppContext, Context};

use super::making::Making;
use super::place::{Mac, place};
use super::rows::Known;
use super::seats::{Seat, seats_everywhere, settle};
use super::{KEY, Sign};
use crate::workspace::Workspace;

/// The worktrees of the repository `root` is in but those of `making`, its default branch and who is where; none: git
/// gave no list.
pub(super) fn look(
    git: &Path,
    root: &Path,
    mut seats: Vec<Seat>,
    making: &Making,
) -> Option<Known> {
    let Listing {
        home,
        worktrees: listed,
    } = list(git, root)?;
    settle(&mut seats, &process_cwd);
    let table = ps_table().unwrap_or_default();
    let real = |p: &Path| real_path(p);
    let listed = making.leave_out(listed, &real);
    let alive = |pid: u32| i32::try_from(pid).is_ok_and(alive);
    let mac = Mac {
        table: &table,
        alive: &alive,
        real: &real,
        cwd: &process_cwd,
    };
    let places = place(&listed, &seats, &mac);
    // Placed: a step more is no news to the rows.
    seats.iter_mut().for_each(|s| s.turns = Vec::new());
    Some(Known {
        home,
        base: base(git, root),
        listed,
        seats,
        places,
        ..Known::default()
    })
}

/// `path` with its links followed, as far down as it is there: a file since deleted is where its folder is.
fn real_path(path: &Path) -> PathBuf {
    let there = path.ancestors().find_map(|up| {
        let real = std::fs::canonicalize(up).ok()?;
        Some(real.join(path.strip_prefix(up).ok()?))
    });
    there.unwrap_or_else(|| path.to_path_buf())
}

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
                Some((look(&git, &root, seats, &making)?, git))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that is gone is still in the worktree it was deleted from, links followed.
    #[cfg(unix)]
    #[test]
    fn a_deleted_file_is_where_its_folder_is() {
        let dir = fuxx_base::test_temp::dir("worktrees-real-path");
        std::fs::create_dir_all(dir.join("b")).unwrap();
        let top = std::fs::canonicalize(&dir).unwrap();
        std::os::unix::fs::symlink(top.join("b"), top.join("link")).unwrap();
        assert_eq!(
            real_path(&top.join("link/src/a.rs")),
            top.join("b/src/a.rs")
        );
        assert_eq!(real_path(&top.join("link")), top.join("b"));
    }
}
