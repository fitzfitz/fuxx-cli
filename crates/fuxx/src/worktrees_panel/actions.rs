//! What a click in the panel does: folds, opens, goes to a tab, starts an agent or a terminal in a worktree, opens a
//! file's diff.
//!
//! Must not: draw.

use std::path::{Path, PathBuf};

use fuxx_text::row_map::FileMode;
use gpui::{Context, Window};

use super::seats::Seat;
use crate::workspace::Workspace;
use crate::workspace_agent::ask_agent;

impl Workspace {
    pub(super) fn fold_worktrees(&mut self, used: bool, cx: &mut Context<Self>) {
        self.panels.worktrees.toggle_section(used);
        self.save_soon(cx);
        cx.notify();
    }

    pub(super) fn open_worktree(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.panels.worktrees.toggle_row(path);
        cx.notify();
    }

    /// Shows `seat`'s tab, its window brought forward.
    pub(super) fn go_to_seat(&mut self, seat: &Seat, window: &mut Window, cx: &mut Context<Self>) {
        let tab = seat.tab;
        self.in_window(seat.window, window, cx, move |ws, window, cx| {
            ws.select_tab(tab, window, cx)
        });
    }

    /// A new agent tab in `path`, in the focused pane: of the agent used last, else Claude.
    pub(super) fn agent_in_worktree(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(pane) = self.model.focused_pane() else {
            return;
        };
        let provider = ask_agent(None, self.agents.last_provider());
        self.new_agent_like(pane, provider, path, None, None, cx);
    }

    /// A new terminal tab in `path`, which is its project too.
    pub(super) fn terminal_in_worktree(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.terminal_in_folder(path.clone(), Some(path), window, cx);
    }

    /// A file's tab in Diff mode; `preview`: until another one is clicked, as in Changes.
    pub(super) fn open_worktree_file(
        &mut self,
        path: PathBuf,
        preview: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if preview {
            self.preview_file_tab(path, FileMode::Diff, window, cx);
        } else {
            self.open_file_tab(path, FileMode::Diff, window, cx);
        }
        cx.notify();
    }
}
