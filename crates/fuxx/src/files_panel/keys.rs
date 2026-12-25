//! What a key or a click on the Files tree does: move the selection, open or close, open a file, filter, `cd`.

use std::path::Path;

use gpui::{Context, ScrollStrategy, Window};

use crate::file_tree::{FileTree, Want};
use crate::workspace::Workspace;

impl Workspace {
    /// The filter box's text changed: the selection stays if it still shows, else the first
    /// matching row.
    pub(super) fn files_query_changed(&mut self, text: String, cx: &mut Context<Self>) {
        let files = &mut self.right_sidebar.files;
        if text == files.query {
            return;
        }
        files.query = text;
        if let Some(tree) = files.tree.as_mut() {
            let shown = tree
                .selected()
                .is_some_and(|s| tree.rows(&files.query).iter().any(|r| r.rel == s));
            if !shown {
                tree.select_next(&files.query);
            }
            files.reveal = Some(ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// A key or click on the tree (`FilesPanel::act`): list the folders it opened, off the UI
    /// thread, or open a file in a tab in the focused pane (selected if that pane already has
    /// it).
    fn files_act(
        &mut self,
        key: impl FnOnce(&mut FileTree, &str) -> Option<Want>,
        preview: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.right_sidebar.files.tree.is_none() {
            return;
        }
        let (want, list) = self.right_sidebar.files.act(key);
        self.files_list(list, cx);
        if let Some(Want::Open(rel)) = want {
            let Some(root) = self.right_sidebar.files.tree.as_ref().map(|t| t.root()) else {
                return;
            };
            let path = root.join(rel);
            let mode = fuxx_text::row_map::FileMode::Plain;
            // A single click previews it (M11t); Enter and a double click open it for good.
            if preview {
                self.preview_file_tab(path, mode, window, cx);
            } else {
                self.open_file_tab(path, mode, window, cx);
            }
        }
        self.right_sidebar.files.reveal = Some(ScrollStrategy::Nearest);
        cx.notify();
    }

    /// A tree key: move the selection, open or close, or open a file.
    pub(super) fn files_key(
        &mut self,
        key: fn(&mut FileTree, &str) -> Option<Want>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.files_act(key, false, window, cx);
    }

    /// Return (in the tree or the filter box): open the selected file, or open or close the
    /// selected folder.
    pub(super) fn files_open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files_key(|tree, query| tree.toggle_selected(query), window, cx);
    }

    /// A click on a row: it's selected; a folder opens or closes, a file opens in a tab.
    pub(crate) fn files_click(
        &mut self,
        rel: &Path,
        is_dir: bool,
        preview: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = |tree: &mut FileTree, _: &str| {
            tree.select(rel);
            if is_dir {
                tree.toggle(rel)
            } else {
                Some(Want::Open(rel.to_path_buf()))
            }
        };
        self.files_act(key, preview, window, cx);
    }

    /// A double-click on folder `rel`: the followed terminal `cd`s there, if it is a local
    /// one at an empty prompt (2026-11-10, your call). Nothing otherwise.
    pub(super) fn files_cd(&mut self, rel: &Path, cx: &mut Context<Self>) {
        let Some(root) = self
            .right_sidebar
            .files
            .tree
            .as_ref()
            .map(|t| t.root().to_path_buf())
        else {
            return;
        };
        let Some(id) = self.right_sidebar.followed else {
            return;
        };
        let Some(session) = self.sessions.items().iter().find(|s| s.id == id) else {
            return;
        };
        if session.ssh.is_some() {
            return; // the tree is this Mac's; the terminal is elsewhere
        }
        let folder = root.join(rel);
        session.view.update(cx, |view, cx| view.cd_to(&folder, cx));
    }

    /// A click on the root header's name line: the root folds away (only the header shows) or
    /// comes back, remembered for the root.
    pub(super) fn files_toggle_root(&mut self, cx: &mut Context<Self>) {
        let files = &mut self.right_sidebar.files;
        if let Some(tree) = files.tree.as_mut() {
            tree.set_root_collapsed(!tree.root_collapsed());
            files.reveal = Some(ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    /// The header's collapse all: every folder closes, the selection goes to its top-level
    /// folder; the filter stays.
    pub(super) fn files_collapse_all(&mut self, cx: &mut Context<Self>) {
        let files = &mut self.right_sidebar.files;
        if let Some(tree) = files.tree.as_mut() {
            tree.collapse_all();
            files.reveal = Some(ScrollStrategy::Nearest);
            cx.notify();
        }
    }
}
