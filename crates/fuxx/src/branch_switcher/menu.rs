//! A row's menu: what may be done with its branch, and why the rest may not.
//!
//! Must not: draw, or change a branch (`edit.rs`).

use fuxx_git::branch_edit::{DeleteFacts, NoDelete, ahead, may_delete, may_rename};
use fuxx_git::branch_list::{LocalRef, RemoteRef, Target};
use fuxx_term::status::Status;
use gpui::{AppContext, ClipboardItem, Context, Window};

use super::act::{Act, Facts, Mark, act, mark};
use super::edit::{no_delete, no_rename};
use super::{BranchSwitcher, Line};

/// What an item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Does {
    /// What Enter does on the row.
    Main,
    Tree,
    Copy,
    Rename,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Rule,
    Can {
        does: Does,
        label: &'static str,
        keys: &'static str,
    },
    /// Greyed, over why.
    Cant {
        label: &'static str,
        why: String,
    },
}

impl Item {
    /// As a test reads it.
    #[cfg(any(test, feature = "ui-shots"))]
    pub fn said(&self) -> String {
        match self {
            Item::Rule => "-".into(),
            Item::Can {
                label, keys: "", ..
            } => label.to_string(),
            Item::Can { label, keys, .. } => format!("{label} ({keys})"),
            Item::Cant { label, why } => format!("{label}: {why}"),
        }
    }
}

/// While it is being found out.
const WAIT: &str = "\u{2026}";
const TREE: &str = "Open in a worktree\u{2026}";

/// What the menu goes by.
pub(super) struct Of<'a> {
    /// What Enter does on the row.
    pub act: &'a Act,
    /// None: only origin has it.
    pub branch: Option<&'a LocalRef>,
    /// None: not looked round yet.
    pub facts: Option<&'a Facts>,
    pub origin: &'a [RemoteRef],
    /// The agent in its worktree, and what it does.
    pub who: Option<&'a (String, Status)>,
    /// Its commits the default branch lacks (none: git gave no answer); none: not counted yet.
    pub ahead: Option<Option<u32>>,
}

pub(super) fn items(of: &Of) -> Vec<Item> {
    let can = |does, label, keys| Item::Can { does, label, keys };
    let first = match of.act {
        Act::Ask => Some("Switch"),
        Act::Way => Some("See what's in the way"),
        Act::GoTo(_) => Some("Go there"),
        Act::OpenWith(_) => Some(TREE),
        Act::Missing(_) | Act::Making | Act::Wait => None,
    };
    let mut all: Vec<Item> = first
        .map(|label| can(Does::Main, label, "\u{21b5}"))
        .into_iter()
        .collect();
    if matches!(of.act, Act::Ask | Act::Way) {
        all.push(can(Does::Tree, TREE, "\u{2318}\u{21b5}"));
    }
    if !all.is_empty() {
        all.push(Item::Rule);
    }
    all.push(can(Does::Copy, "Copy name", ""));
    if let Some(b) = of.branch {
        all.push(match keeps_its_name(b, of) {
            None => can(Does::Rename, "Rename", ""),
            Some(why) => Item::Cant {
                label: "Rename",
                why,
            },
        });
        all.push(Item::Rule);
        all.push(match stays(b, of) {
            None => can(Does::Delete, "Delete\u{2026}", ""),
            Some(why) => Item::Cant {
                label: "Delete",
                why,
            },
        });
    }
    all
}

fn keeps_its_name(b: &LocalRef, of: &Of) -> Option<String> {
    let Some(facts) = of.facts else {
        return Some(WAIT.into());
    };
    if let Err(no) = may_rename(b, facts.base.as_ref(), of.origin, facts.held.as_ref()) {
        return Some(no_rename(&no).into());
    }
    match of.who {
        Some((who, Status::Working)) => Some(format!("{who} is working in it")),
        Some((who, Status::Waiting)) => Some(format!("{who} waits for you in it")),
        _ => None,
    }
}

fn stays(b: &LocalRef, of: &Of) -> Option<String> {
    let facts = of.facts;
    let base = facts.and_then(|f| f.base.as_ref());
    let merged = facts.is_some_and(|f| f.merged.contains(&b.name));
    let ahead = if merged { Some(Some(0)) } else { of.ahead };
    let known = DeleteFacts {
        branch: b,
        base,
        held: facts.and_then(|f| f.held.as_ref().map(|held| held.contains(&b.name))),
        ahead: ahead.flatten(),
    };
    let no = may_delete(&known).err()?;
    let looks = facts.is_none() || (known.held.is_some() && base.is_some() && ahead.is_none());
    if no == NoDelete::Unknown && looks {
        return Some(WAIT.into());
    }
    let main = base.map_or("", |base| &base.name);
    Some(no_delete(&no, main))
}

/// The menu that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Menu {
    pub target: Target,
    /// Which of those that can be chosen is lit.
    pub lit: usize,
}

impl BranchSwitcher {
    /// The branch `target` is, here.
    pub(super) fn local(&self, target: &Target) -> Option<&LocalRef> {
        let Target::Local(name) = target else {
            return None;
        };
        self.snapshot
            .as_ref()?
            .local
            .iter()
            .find(|b| b.name == *name)
    }

    /// The open menu's items.
    pub(super) fn menu_items(&self) -> Vec<Item> {
        let row = self.menu.as_ref().and_then(|menu| {
            let same = |row: &&fuxx_git::branch_list::Row| row.target == menu.target;
            self.rows.iter().find(same)
        });
        let Some(row) = row else {
            return Vec::new();
        };
        let facts = self.facts.as_ref();
        let branch = self.local(&row.target);
        let who = match mark(row, facts, &self.around.seats()) {
            Some(Mark::Who(who, status)) => Some((who, status)),
            _ => None,
        };
        items(&Of {
            act: &act(row, facts),
            branch,
            facts,
            origin: self.snapshot.as_ref().map_or(&[], |s| &s.origin),
            who: who.as_ref(),
            ahead: branch.and_then(|b| self.ahead.get(&b.commit).copied()),
        })
    }

    fn choices(&self) -> Vec<Item> {
        let mut all = self.menu_items();
        all.retain(|item| matches!(item, Item::Can { .. }));
        all
    }

    /// The lit one.
    pub(super) fn menu_lit(&self) -> Option<Item> {
        let lit = self.menu.as_ref()?.lit;
        let mut all = self.choices();
        // Fewer than there were: what it found out took one away.
        let last = all.len().checked_sub(1)?;
        Some(all.swap_remove(lit.min(last)))
    }

    /// Opens the lit row's menu.
    pub(super) fn open_menu(&mut self, cx: &mut Context<Self>) {
        let line = self.selectable.get(self.selected);
        let Some(Line::Row(i)) = line.and_then(|&at| self.lines.get(at)) else {
            return;
        };
        if !self.on_list() {
            return;
        }
        let target = self.rows[*i].target.clone();
        self.menu = Some(Menu { target, lit: 0 });
        self.note = None;
        self.count_ahead(cx);
        cx.notify();
    }

    /// The menu of the row at `place` in `selectable`.
    pub(super) fn open_menu_at(&mut self, place: usize, cx: &mut Context<Self>) {
        self.point_at(place, cx);
        self.open_menu(cx);
    }

    pub(super) fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
    }

    /// ↑ ↓ in the menu, round its ends.
    pub(super) fn menu_by(&mut self, delta: i32, cx: &mut Context<Self>) {
        let all = self.choices().len();
        if let Some(menu) = &mut self.menu {
            let by = &fuxx_ui::components::list::WRAP;
            menu.lit = fuxx_ui::components::list::step(Some(menu.lit), all, delta, by).unwrap_or(0);
            cx.notify();
        }
    }

    pub(super) fn point_in_menu(&mut self, lit: usize, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu.as_mut().filter(|menu| menu.lit != lit) {
            menu.lit = lit;
            cx.notify();
        }
    }

    /// The lit item is chosen.
    pub(super) fn run_lit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lit = self.menu_lit();
        let Some(menu) = self.menu.take() else {
            return;
        };
        cx.notify();
        let Some(Item::Can { does, .. }) = lit else {
            return;
        };
        let target = menu.target;
        match does {
            Does::Main => self.choose_target(&target, false, cx),
            Does::Tree => self.choose_target(&target, true, cx),
            Does::Copy => {
                let name = target.name().to_string();
                self.tell(format!("Copied {name}"));
                cx.write_to_clipboard(ClipboardItem::new_string(name));
            }
            Does::Rename => self.start_rename(target, window, cx),
            Does::Delete => self.start_delete(&target, cx),
        }
    }

    /// Counts what the default branch lacks of the open menu's branch, unless it is known.
    pub(super) fn count_ahead(&mut self, cx: &mut Context<Self>) {
        let base = self.facts.as_ref().and_then(|f| f.base.clone());
        let branch = self.menu.as_ref().and_then(|menu| self.local(&menu.target));
        let (Some(base), Some(b), Some(s)) = (base, branch, &self.snapshot) else {
            return;
        };
        let merged = self
            .facts
            .as_ref()
            .is_some_and(|f| f.merged.contains(&b.name));
        if !self.live || merged || self.ahead.contains_key(&b.commit) {
            return;
        }
        let (git, root, commit) = (self.repo.git.clone(), s.root.clone(), b.commit.clone());
        let generation = self.generation;
        let task = cx.background_spawn(async move {
            let n = ahead(&git, &root, &commit, &base);
            (commit, n)
        });
        cx.spawn(async move |this, cx| {
            let (commit, n) = task.await;
            this.update(cx, |this, cx| {
                // Of an older read: the default branch may be elsewhere now.
                if generation == this.generation {
                    this.ahead.insert(commit, n);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
