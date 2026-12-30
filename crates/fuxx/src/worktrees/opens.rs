//! Going to a worktree: its tab, or a new agent or terminal in it.
//!
//! Must not: make a worktree, or draw.

use std::path::PathBuf;

use fuxx_git::worktrees::Home;
use fuxx_workspace::model::PaneId;
use gpui::{Context, Window};

use super::seats::Seat;
use crate::new_tab::AgentRow;
use crate::workspace::Workspace;

/// What opens in the new worktree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opens {
    /// The agent of this preset.
    Agent(usize),
    Terminal,
    Nothing,
}

/// What Open offers: the agents you have, in the presets' order, then a terminal, then nothing.
pub(crate) fn choices(agents: &[AgentRow]) -> Vec<(Opens, String)> {
    let there = agents.iter().filter(|a| a.enabled());
    let mut all: Vec<_> = there
        .map(|a| (Opens::Agent(a.preset), a.name.clone()))
        .collect();
    all.push((Opens::Terminal, "Terminal".into()));
    all.push((Opens::Nothing, "Nothing".into()));
    all
}

/// The agent `last` (used last), else the first you have, else a terminal.
pub(crate) fn first_choice(agents: &[AgentRow], last: &str) -> Opens {
    let mut there = agents.iter().filter(|a| a.enabled());
    let used = there.clone().find(|a| a.provider == Some(last));
    used.or_else(|| there.next())
        .map_or(Opens::Terminal, |a| Opens::Agent(a.preset))
}

impl Workspace {
    /// Shows `seat`'s tab, its window brought forward.
    pub(crate) fn go_to_seat(&mut self, seat: &Seat, window: &mut Window, cx: &mut Context<Self>) {
        let tab = seat.tab;
        self.in_window(seat.window, window, cx, move |ws, window, cx| {
            ws.select_tab(tab, window, cx)
        });
    }

    /// A new terminal tab in `path`, which is its project too.
    pub(crate) fn terminal_in_worktree(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.terminal_in_folder(path.clone(), Some(path), window, cx);
    }

    /// Opens what was asked for in the worktree at `path`: in `pane`, else, that one closed, the focused one.
    pub(crate) fn open_in_worktree(
        &mut self,
        opens: Opens,
        path: PathBuf,
        home: Option<Home>,
        pane: Option<PaneId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if opens == Opens::Nothing {
            // The section it unfolded.
            self.save_soon(cx);
            return;
        }
        if pane.is_some_and(|pane| self.model.focus_pane(pane)) {
            self.sync();
        }
        let Some(pane) = self.model.focused_pane() else {
            return;
        };
        self.focus_active(window, cx);
        // Right before its tab, which else starts in a group of its own: `sync` forgets those of folders without one.
        self.learn_homes(home.map(|home| (path.clone(), home)).into_iter().collect());
        match opens {
            Opens::Agent(n) => {
                let tab = crate::new_tab::PresetTab {
                    preset: n,
                    in_terminal: false,
                    folder: Some(path),
                    page: None,
                };
                self.new_preset_tab(pane, tab, window, cx);
            }
            Opens::Terminal => self.terminal_in_worktree(path, window, cx),
            Opens::Nothing => {}
        }
    }
}

#[cfg(test)]
#[path = "opens_tests.rs"]
pub(crate) mod tests;
