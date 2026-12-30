//! The folders each agent tab's agent worked in last, kept with the tab: a tab whose chat isn't in still shows its
//! worktree in use (chore, 2026-12-30).
//!
//! Must not: judge which worktree a tab is in (`place`), or read the disk on the UI thread, but at quit.

use std::path::{Path, PathBuf};

use fuxx_base::paths::home;
use fuxx_workspace::model::TabId;
use gpui::Context;

use super::steps::{Place, Turn};
use crate::agent_tab::AgentTabEvent;
use crate::agent_tab::tab_item::AgentData;
use crate::workspace::Workspace;

/// The worktrees `turns` worked in, turn by turn, the latest first; `git`: what a folder's `.git` is. A set seen in a
/// later turn isn't told again.
fn tops(turns: &[Turn], git: &dyn Fn(&Path) -> Option<Git>) -> Vec<Vec<PathBuf>> {
    let mut found: Vec<Vec<PathBuf>> = Vec::new();
    for turn in turns {
        let mut set: Vec<PathBuf> = turn.iter().filter_map(|p| top(p, git)).collect();
        set.sort();
        set.dedup();
        if !set.is_empty() && !found.contains(&set) {
            found.push(set);
        }
    }
    found
}

/// What a folder's `.git` says it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Git {
    /// A project's own folder.
    Main,
    Worktree,
}

fn on_disk(dir: &Path) -> Option<Git> {
    let git = std::fs::metadata(dir.join(".git")).ok()?;
    Some(if git.is_dir() {
        Git::Main
    } else {
        Git::Worktree
    })
}

/// The worktree `place` is in; one not named in full doesn't put an agent in a project's own folder (as in `place`).
fn top(place: &Place, git: &dyn Fn(&Path) -> Option<Git>) -> Option<PathBuf> {
    let (top, git) = (place.path.ancestors()).find_map(|dir| Some((dir, git(dir)?)))?;
    (place.sure || git == Git::Worktree).then(|| top.to_path_buf())
}

/// The turns `kept` stands for.
pub(super) fn as_turns(kept: &[Vec<PathBuf>]) -> Vec<Turn> {
    let place = |path: &PathBuf| Place {
        path: path.clone(),
        sure: true,
    };
    kept.iter()
        .map(|set| set.iter().map(place).collect())
        .collect()
}

/// Where an agent worked: by the chat, once it is `whole` and says so; else as kept with its tab.
pub(super) fn turns_or_kept(
    turns: Vec<Turn>,
    whole: bool,
    kept: Option<&[Vec<PathBuf>]>,
) -> Vec<Turn> {
    match kept {
        Some(kept) if !kept.is_empty() && (turns.is_empty() || !whole) => as_turns(kept),
        _ => turns,
    }
}

/// What to keep now, when it changes: `found` in the chat, `whole` as above, over what was `kept`. Nothing found keeps
/// what there is, and in a whole chat says so to a tab that kept nothing.
fn next(
    found: Vec<Vec<PathBuf>>,
    whole: bool,
    kept: Option<&Vec<Vec<PathBuf>>>,
) -> Option<Vec<Vec<PathBuf>>> {
    let keep = match (found.is_empty(), kept) {
        (false, _) => true,
        (true, None) => whole,
        (true, Some(_)) => false,
    };
    (keep && kept != Some(&found)).then_some(found)
}

impl Workspace {
    /// What agent tab `tab` told the Workspace: when its agent may have worked somewhere else, that is kept.
    pub(crate) fn worked_after(
        &mut self,
        tab: TabId,
        event: &AgentTabEvent,
        cx: &mut Context<Self>,
    ) {
        if !matches!(
            event,
            AgentTabEvent::ChatIn
                | AgentTabEvent::TurnEnded
                | AgentTabEvent::Stopped { .. }
                | AgentTabEvent::EditDone { .. }
        ) {
            return;
        }
        let Some((turns, whole)) = self.chat_turns(tab, home().as_deref(), cx) else {
            return;
        };
        let task = cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { tops(&turns, &on_disk) })
                .await;
            this.update(cx, |this, _| {
                if this.set_worked(tab, found, whole) {
                    this.save();
                }
            })
            .ok();
        });
        // A newer look takes an older one's place.
        if let Some(slot) = self.agents.slot_mut(tab) {
            slot.keeping = Some(task);
        }
    }

    /// Quitting: a turn going on has told nothing yet.
    pub(crate) fn keep_worked_at_quit(&mut self, cx: &mut Context<Self>) {
        let home = home();
        let tabs: Vec<TabId> = self.agents.slots().map(|(tab, _)| tab).collect();
        let mut changed = false;
        for tab in tabs {
            if let Some((turns, whole)) = self.chat_turns(tab, home.as_deref(), cx) {
                changed |= self.set_worked(tab, tops(&turns, &on_disk), whole);
            }
        }
        if changed {
            self.save();
        }
    }

    fn set_worked(&mut self, tab: TabId, found: Vec<Vec<PathBuf>>, whole: bool) -> bool {
        let Some(agent) = self.model.data_of_mut::<AgentData>(tab) else {
            return false;
        };
        let next = next(found, whole, agent.worked.as_ref());
        let changed = next.is_some();
        if changed {
            agent.worked = next;
        }
        changed
    }
}

#[cfg(test)]
#[path = "worked_tests.rs"]
mod tests;
