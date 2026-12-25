//! The Files panel brought up to date, off the UI thread: its root, its open folders' listings and git's marks.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use gpui::Context;

use crate::file_tree::{self, FileTree};
use crate::right_sidebar::{Panel, due, find_root};
use crate::workspace::Workspace;
use fuxx_git::run::find_git;
use fuxx_git::status::{self as git_status, DirEntry};

/// A folder's listing as the background job hands it to the tree.
pub(super) struct Listed {
    /// Shown entries, sorted, at most `file_tree::CAP`.
    pub(super) entries: Vec<DirEntry>,
    pub(super) more: usize,
    /// What git ignores in it (paths from the root); none: git didn't answer (the folder's last
    /// answer stays, and filtered these entries).
    pub(super) ignored: Option<HashSet<PathBuf>>,
    /// Its folders holding a `.git`: nested repos and submodules (paths from the root).
    pub(super) nested: HashSet<PathBuf>,
}

/// Folder `rel`'s listing (from the `root`) as the tree shows it, read off the UI thread: its
/// entries with names precomposed (as git prints them) and sorted; in a repo, what git ignores
/// in it (one batch) and which of its folders are nested repos; then `file_tree::shown_entries`
/// (the ignored and hidden left out before the cap). When git doesn't answer (slow or failing),
/// the folder's last answer (`last`) filters it, so `target/` doesn't show until the next one.
fn list_folder(
    git: Option<&Path>,
    root: &Path,
    rel: &Path,
    in_repo: bool,
    last: Option<HashSet<PathBuf>>,
) -> Listed {
    let dir = root.join(rel);
    let (entries, _) = git_status::list_dir(&dir, usize::MAX);
    let mut entries: Vec<DirEntry> = entries
        .into_iter()
        .map(|e| DirEntry {
            name: file_tree::nfc(&e.name),
            is_dir: e.is_dir,
        })
        .collect();
    file_tree::sort_entries(&mut entries);
    let ignored = match git.filter(|_| in_repo) {
        Some(git) => {
            let paths: Vec<PathBuf> = entries.iter().map(|e| rel.join(&e.name)).collect();
            git_status::ignored(git, root, &paths)
        }
        None => Some(HashSet::new()),
    };
    let filter = ignored.as_ref().or(last.as_ref());
    let none = HashSet::new();
    let (entries, more) = file_tree::shown_entries(rel, entries, filter.unwrap_or(&none), in_repo);
    let nested = entries
        .iter()
        .filter(|e| in_repo && e.is_dir && dir.join(&e.name).join(".git").exists())
        .map(|e| rel.join(&e.name))
        .collect();
    Listed {
        entries,
        more,
        ignored,
        nested,
    }
}

impl Workspace {
    /// Bring the Files panel up to date (only while the sidebar can be seen): a new terminal
    /// folder looks its root up (a new root re-roots the tree); otherwise, every 2 s (at once
    /// when asked: shown, another terminal), the open folders are listed again and the marks
    /// read. All of it off the UI thread; an SSH terminal's files aren't looked at.
    pub(crate) fn refresh_files(&mut self, cx: &mut Context<Self>) {
        let folder = self.right_sidebar_folder(cx);
        let files = &mut self.right_sidebar.files;
        // An SSH terminal, or none with a folder: no tree, so no key or click acts on the last
        // one's (its note shows instead).
        let Some((folder, false)) = folder else {
            if files.tree.is_some() || files.folder.is_some() {
                files.forget();
                files.folder = None;
                cx.notify();
            }
            return;
        };
        let now = Instant::now();
        if files.needs_root(&folder, now) {
            files.folder = Some(folder.clone());
            files.rooting = true;
            cx.spawn(async move |this, cx| {
                let asked = folder.clone();
                let found = cx
                    .background_executor()
                    .spawn(async move { find_root(&asked) })
                    .await;
                this.update(cx, |this, cx| {
                    let files = &mut this.right_sidebar.files;
                    // The terminal has moved on since: its own lookup is under way.
                    if files.folder.as_ref() != Some(&folder) {
                        return;
                    }
                    // No answer from git: un-rooted, asked again on a later tick.
                    let Some((root, in_repo, revealed)) = found else {
                        files.unanswered(Instant::now());
                        cx.notify();
                        return;
                    };
                    files.rooting = false;
                    files.rooted(root, in_repo, revealed);
                    files.refreshed = None;
                    // A file tab focused: the new tree shows it (M11ac).
                    this.follow_active_file(cx);
                    // Not while another panel shows: it refreshes when shown again.
                    if this.right_panel_works(Panel::Files, cx) {
                        this.refresh_files(cx);
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
            return;
        }
        if files.rooting || files.refreshing || !due(files.refreshed, files.wait, now) {
            return;
        }
        let Some(tree) = files.tree.as_ref() else {
            return;
        };
        // While the root is folded away (no rows), its open folders are still listed and
        // marked: unfolding then shows a fresh tree at once, not one as stale as the fold.
        let (root, in_repo, folders) = (
            tree.root().to_path_buf(),
            files.in_repo,
            tree.open_folders(),
        );
        let mut last = files.last_ignored(&folders);
        files.refreshing = true;
        files.refreshed = Some(now);
        cx.spawn(async move |this, cx| {
            let at = root.clone();
            let (listings, marks) = cx
                .background_executor()
                .spawn(async move {
                    let git = in_repo.then(find_git).flatten();
                    let listings: Vec<_> = folders
                        .into_iter()
                        .map(|rel| {
                            let was = last.remove(&rel);
                            let listing = list_folder(git.as_deref(), &at, &rel, in_repo, was);
                            (rel, listing)
                        })
                        .collect();
                    // Outside a repo (or with no git): nothing to mark, an answer all the same.
                    let marks = match git {
                        Some(git) => git_status::status(&git, &at),
                        None => Some(HashMap::new()),
                    };
                    (listings, marks)
                })
                .await;
            this.update(cx, |this, cx| {
                let files = &mut this.right_sidebar.files;
                let before = files.tree.as_ref().map(FileTree::generation);
                if files.apply_refresh(&root, listings, marks)
                    && files.tree.as_ref().map(FileTree::generation) != before
                {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// List folders `rels` of the tree (just opened), off the UI thread; one already being
    /// listed isn't asked for again.
    pub(crate) fn files_list(&mut self, rels: Vec<PathBuf>, cx: &mut Context<Self>) {
        let files = &mut self.right_sidebar.files;
        let Some(tree) = files.tree.as_ref() else {
            return;
        };
        let (root, in_repo) = (tree.root().to_path_buf(), files.in_repo);
        let rels: Vec<PathBuf> = rels
            .into_iter()
            .filter(|rel| files.listing.insert(rel.clone()))
            .collect();
        if rels.is_empty() {
            return;
        }
        let mut last = files.last_ignored(&rels);
        cx.spawn(async move |this, cx| {
            let at = root.clone();
            let listings: Vec<_> = cx
                .background_executor()
                .spawn(async move {
                    let git = in_repo.then(find_git).flatten();
                    rels.into_iter()
                        .map(|rel| {
                            let was = last.remove(&rel);
                            let listing = list_folder(git.as_deref(), &at, &rel, in_repo, was);
                            (rel, listing)
                        })
                        .collect()
                })
                .await;
            this.update(cx, |this, cx| {
                this.right_sidebar.files.listed(&root, listings);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
