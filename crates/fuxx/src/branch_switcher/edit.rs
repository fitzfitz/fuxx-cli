//! Renaming a branch in its row, and deleting one after a question. `fuxx_git::branch_edit` does both, and looks again
//! right before.
//!
//! Must not: draw, or run git on the UI thread.

use fuxx_git::branch_edit::{self, NoDelete, NoRename, NotDone};
use fuxx_git::branch_list::Target;
use fuxx_git::branch_name::{clash, tidy};
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use gpui::{AppContext, Context, Entity, Focusable, Subscription, Window};

use super::{BranchSwitcher, BranchSwitcherEvent, Step};
use crate::worktrees_panel::bad_name;

const RENAMING: &str = "Renaming\u{2026}";
pub(super) const DELETING: &str = "Deleting\u{2026}";
const REBASE: &str = "In the middle of a rebase";
const LINKED: &str = "Another branch name leads to it";

/// Why it keeps its name.
pub(super) fn no_rename(no: &NoRename) -> &'static str {
    match no {
        NoRename::Default => "The default branch keeps its name",
        NoRename::OnOrigin => "It is on origin too",
        NoRename::Held => REBASE,
        NoRename::Linked => LINKED,
    }
}

/// Why it stays; `main`: the default branch.
pub(super) fn no_delete(no: &NoDelete, main: &str) -> String {
    match no {
        NoDelete::Default => "The default branch stays".into(),
        NoDelete::Worktree => "Open in a worktree".into(),
        NoDelete::Held => REBASE.into(),
        NoDelete::Linked => LINKED.into(),
        NoDelete::Ahead(1) => format!("1 commit isn't in {main}"),
        NoDelete::Ahead(n) => format!("{n} commits aren't in {main}"),
        NoDelete::Unknown => "Can't tell if it is merged".into(),
    }
}

/// Why nothing was done with branch `name`.
pub(super) fn not_done(no: &NotDone, name: &str, main: &str) -> String {
    match no {
        NotDone::Name(bad) => bad_name(bad, name),
        NotDone::Rename(no) => no_rename(no).into(),
        NotDone::Delete(no) => no_delete(no, main),
        NotDone::Moved => format!("{name} has changed: it was left as it is"),
        NotDone::Git(words) => words.clone(),
    }
}

/// The name being typed in a row.
pub(super) struct Rename {
    pub target: Target,
    pub input: Entity<NameInput>,
    /// Why the name that was tried can't be, until it is another.
    pub why: Option<String>,
    tried: String,
    _events: Subscription,
    _changes: Subscription,
}

/// The question before a branch goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Delete {
    pub name: String,
    /// Where it was when it was judged: it only goes from there.
    pub commit: String,
    /// The default branch, which has all of it.
    pub main: String,
}

impl BranchSwitcher {
    /// What the default branch is called.
    pub(super) fn main_name(&self) -> String {
        let base = self.facts.as_ref().and_then(|f| f.base.as_ref());
        base.map_or_else(String::new, |base| base.name.clone())
    }

    /// The row of `target` becomes a box with its name, the last part selected.
    pub(super) fn start_rename(
        &mut self,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = target.name().to_string();
        let input = cx.new(|cx| {
            let last = name.rfind('/').map_or(0, |at| at + 1);
            let mut input = NameInput::new(name.clone(), window, cx);
            input.bare();
            input.select_range(last..name.len());
            input
        });
        let events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            match event {
                NameInputEvent::Confirm(text) => this.rename_to(tidy(text), window, cx),
                NameInputEvent::Cancel => {
                    let blurred = !input.focus_handle(cx).is_focused(window);
                    if this.busy.is_some() {
                        this.refocus |= blurred;
                        return;
                    }
                    let in_box = this.input.focus_handle(cx).is_focused(window);
                    this.end_rename(window, cx);
                    // The keyboard went elsewhere: the popup goes, as it does from its box.
                    if blurred && !in_box {
                        cx.emit(BranchSwitcherEvent::Cancel);
                    }
                }
            }
        });
        let changes = cx.observe(&input, |this, input, cx| {
            let Some(rename) = &mut this.rename else {
                return;
            };
            if rename.why.is_some() && input.read(cx).text() != rename.tried {
                rename.why = None;
                cx.notify();
            }
        });
        input.focus_handle(cx).focus(window, cx);
        self.rename = Some(Rename {
            target,
            input,
            why: None,
            tried: String::new(),
            _events: events,
            _changes: changes,
        });
    }

    fn end_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.take().is_some() {
            self.input.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    fn rename_to(&mut self, new: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.as_mut().filter(|_| self.busy.is_none()) else {
            return;
        };
        let old = rename.target.name().to_string();
        if new == old {
            return self.end_rename(window, cx);
        }
        rename.tried = rename.input.read(cx).text().to_string();
        let Some(root) = self.snapshot.as_ref().map(|s| s.root.clone()) else {
            return;
        };
        self.busy = Some(RENAMING.into());
        let (git, live) = (self.repo.git.clone(), self.live);
        let (from, to) = (old.clone(), new.clone());
        let mut others = self.branch_names();
        others.retain(|name| *name != old);
        let task = cx.background_spawn(async move {
            match live {
                true => branch_edit::rename(&git, &root, &from, &to),
                false => clash(&to, &others).map_or(Ok(()), |bad| Err(NotDone::Name(bad))),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let done = task.await;
            this.update_in(cx, |this, window, cx| {
                this.renamed(&old, new, done, window, cx)
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn renamed(
        &mut self,
        old: &str,
        new: String,
        done: Result<(), NotDone>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.idle(cx);
        match done {
            Ok(()) => {
                self.end_rename(window, cx);
                self.tell(format!("Renamed to {new}"));
                if let Some(s) = self.snapshot.as_mut().filter(|_| !self.live) {
                    let mut all = s.local.iter_mut();
                    all.find(|b| b.name == old).expect("its row").name = new.clone();
                }
                self.follow = Some(Target::Local(new));
                self.read_again(cx);
            }
            Err(no) => {
                // A name is judged by the new one, all else by the branch.
                let name = if matches!(no, NotDone::Name(_)) {
                    &new
                } else {
                    old
                };
                let why = not_done(&no, name, &self.main_name());
                if let Some(rename) = &mut self.rename {
                    rename.why = Some(why);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn start_delete(&mut self, target: &Target, cx: &mut Context<Self>) {
        let Some(b) = self.local(target) else {
            return;
        };
        self.step = Step::Delete(Delete {
            name: b.name.clone(),
            commit: b.commit.clone(),
            main: self.main_name(),
        });
        cx.notify();
    }

    /// The question's Delete.
    pub(super) fn delete_it(&mut self, cx: &mut Context<Self>) {
        let Step::Delete(ask) = self.step.clone() else {
            return;
        };
        let root = self.snapshot.as_ref().map(|s| s.root.clone());
        let Some(root) = root.filter(|_| self.busy.is_none()) else {
            return;
        };
        self.busy = Some(DELETING.into());
        let (git, live, gone) = (self.repo.git.clone(), self.live, ask.clone());
        let task = cx.background_spawn(async move {
            match live {
                true => branch_edit::delete(&git, &root, &gone.name, &gone.commit),
                false => Ok(()),
            }
        });
        cx.spawn(async move |this, cx| {
            let done = task.await;
            this.update(cx, |this, cx| this.deleted(&ask, done, cx))
                .ok();
        })
        .detach();
        cx.notify();
    }

    fn deleted(&mut self, ask: &Delete, done: Result<(), NotDone>, cx: &mut Context<Self>) {
        self.idle(cx);
        self.step = Step::List;
        match done {
            Ok(()) => {
                self.tell(format!("Deleted {}", ask.name));
                if let Some(s) = self.snapshot.as_mut().filter(|_| !self.live) {
                    s.local.retain(|b| b.name != ask.name);
                }
            }
            Err(no) => self.refuse(not_done(&no, &ask.name, &ask.main)),
        }
        self.read_again(cx);
        cx.notify();
    }
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
