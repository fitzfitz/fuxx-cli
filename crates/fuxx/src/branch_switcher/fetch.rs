//! Fetching origin: by itself as the popup opens, by the button, and for a typed name.
//!
//! Must not: draw.

use std::time::Instant;

use gpui::Context;

use fuxx_git::branch_list::{self, InWay, Target};
use fuxx_git::branches::{self as branch_git, FetchMode, Snapshot};

use super::{BranchSwitcher, FetchState};

pub(super) const FETCHING: &str = "Fetching\u{2026}";

/// A typed name's fetch, and what came of it.
pub(super) enum Typed {
    /// On origin now: the repo read again (none if that failed) and the branch's conflict
    /// count (none: unknown).
    Found {
        name: String,
        snapshot: Option<Box<Snapshot>>,
        count: Option<InWay>,
    },
    NotFound(String),
    /// git's first line.
    Failed(String),
}

/// The typed name's row.
pub(super) fn typed_text(name: &str) -> String {
    format!("Check out {name} from origin")
}

pub(super) fn not_found(name: &str) -> String {
    format!("Branch {name} not found")
}

pub(super) fn looking_for(name: &str) -> String {
    format!("Looking for {name} on origin\u{2026}")
}

pub(super) fn fetch_failed(why: &str) -> String {
    format!("Fetch failed: {why}")
}

impl BranchSwitcher {
    /// Fetch origin in the background (one at a time), then read again.
    pub(super) fn start_fetch(&mut self, mode: FetchMode, cx: &mut Context<Self>) {
        if self.fetch == FetchState::Running {
            return;
        }
        // A seeded switcher (the screenshots) runs no git: it only shows the fetch running.
        if !self.live {
            self.fetch = FetchState::Running;
            cx.notify();
            return;
        }
        let Some(root) = self
            .snapshot
            .as_ref()
            .filter(|s| s.has_origin)
            .map(|s| s.root.clone())
        else {
            return;
        };
        self.fetch = FetchState::Running;
        let git = self.repo.git.clone();
        let task = cx.background_executor().spawn({
            let root = root.clone();
            async move { branch_git::fetch(&git, &root, mode) }
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.fetch = match result {
                    Ok(()) => {
                        this.fetched = Some(Instant::now());
                        FetchState::Idle
                    }
                    Err(why) => FetchState::Failed(why),
                };
                let git = this.repo.git.clone();
                this.read_with(move || branch_git::read(&git, &root), false, cx);
                // A typed name waited for this fetch: its own starts now.
                if let Some(name) = this.pending_typed.take() {
                    this.run_typed_fetch(name, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The typed name: fetch it from origin (busy meanwhile; the user asked, so a credential
    /// helper may open its window). Found: the repo read again and the branch's conflict
    /// counted, then its confirmation. Not on origin: `Branch <name> not found`, nothing made.
    /// While a fetch runs it waits for it to land first (the two would contend for origin's
    /// refs), busy and looking. A seeded switcher fetches nothing (nothing happens, unless it
    /// waits on its never-ending fetch).
    pub(super) fn fetch_typed(&mut self, name: String, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(looking_for(&name));
        if self.fetch == FetchState::Running {
            self.pending_typed = Some(name);
            return;
        }
        self.run_typed_fetch(name, cx);
    }

    /// The typed name's fetch itself (`fetch_typed`), then `fetched_typed`.
    pub(super) fn run_typed_fetch(&mut self, name: String, cx: &mut Context<Self>) {
        let root = self.snapshot.as_ref().map(|s| s.root.clone());
        let Some(root) = root.filter(|_| self.live) else {
            self.idle(cx);
            return;
        };
        self.busy = Some(looking_for(&name));
        let (git, dir) = (self.repo.git.clone(), self.repo.dir.clone());
        let task = cx.background_executor().spawn(async move {
            match branch_git::fetch_branch(&git, &root, &name, FetchMode::Button) {
                Ok(true) => {
                    let snapshot = branch_git::read(&git, &dir);
                    let target = Target::Origin(name.clone());
                    let count = snapshot.as_ref().and_then(|s| {
                        if s.dirty.is_empty() {
                            return Some(InWay::new());
                        }
                        branch_git::changed(&git, &s.root, &target)
                            .map(|changed| branch_list::in_way(&s.dirty, &changed))
                    });
                    Typed::Found {
                        name,
                        snapshot: snapshot.map(Box::new),
                        count,
                    }
                }
                Ok(false) => Typed::NotFound(name),
                Err(why) => Typed::Failed(why),
            }
        });
        cx.spawn(async move |this, cx| {
            let typed = task.await;
            let _ = this.update(cx, |this, cx| this.fetched_typed(typed, cx));
        })
        .detach();
    }

    pub(super) fn fetched_typed(&mut self, typed: Typed, cx: &mut Context<Self>) {
        self.idle(cx);
        match typed {
            Typed::Found {
                name,
                snapshot,
                count,
            } => {
                let read = snapshot.is_some();
                if let Some(snapshot) = snapshot {
                    self.set_snapshot(*snapshot);
                }
                if let Some(n) = count.clone() {
                    self.conflicts.insert(name.clone(), n);
                    // Counted on the read that came with it, which is the current one now.
                    if read {
                        self.fresh.insert(name.clone());
                    }
                    self.rebuild_rows();
                    self.relist(true);
                }
                self.confirm(Target::Origin(name), count.map(|files| files.len()), true);
            }
            Typed::NotFound(name) => self.note = Some(not_found(&name)),
            Typed::Failed(why) => self.note = Some(fetch_failed(&why)),
        }
        cx.notify();
    }

    /// `Fetching…` while a fetch runs, `Fetch failed: …` after one failed.
    pub(super) fn status(&self) -> Option<String> {
        match &self.fetch {
            FetchState::Idle => None,
            FetchState::Running => Some(FETCHING.to_string()),
            FetchState::Failed(why) => Some(fetch_failed(why)),
        }
    }
}
