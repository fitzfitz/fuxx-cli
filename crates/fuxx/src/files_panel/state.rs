//! The Files panel's state: its tree and what it was made from, its filter box, focus and scroll, and the background work
//! under way. Must not: read the disk (`refresh`) or draw.

#[cfg(feature = "ui-shots")]
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{Entity, FocusHandle, ScrollStrategy, Subscription, UniformListScrollHandle, px};

use super::refresh::Listed;
use super::{FILE_ROW, LIST_TOP};
use crate::file_tree::{FileTree, Row, RowCache, TreeMemory, Want};
use crate::right_sidebar::{REFRESH, back_off, due};
use fuxx_git::status::Mark;
use fuxx_ui::components::name_input::NameInput;

/// The Files panel: its tree and what it was made from, its filter box, focus and scroll, and
/// the background work under way.
pub(crate) struct FilesPanel {
    pub(crate) tree: Option<FileTree>,
    /// The tree's root is a repo's.
    pub(super) in_repo: bool,
    /// The terminal folder the tree was last made for.
    pub(super) folder: Option<PathBuf>,
    /// Each root's open folders and whether it was folded away, for the run.
    memory: HashMap<PathBuf, TreeMemory>,
    /// What git ignores in each listed folder (all of it goes to the tree).
    pub(super) ignored: HashMap<PathBuf, HashSet<PathBuf>>,
    /// The rows drawn, built again only when the tree or the filter changes.
    pub(crate) rows: Rc<Vec<Row>>,
    pub(super) cache: RowCache,
    pub(crate) input: Option<Entity<NameInput>>,
    /// The panel's own focus (filter box and tree): the tree's keys, and what closing the
    /// sidebar checks.
    pub(crate) focus: Option<FocusHandle>,
    /// The filter box's text as last read.
    pub(super) query: String,
    pub(super) scroll: UniformListScrollHandle,
    /// Scroll the selected row into view once it's drawn (a new tree, a key).
    pub(crate) reveal: Option<ScrollStrategy>,
    /// The tree root and file last followed (M11ac: the focused pane's file tab); none while
    /// no file tab has the focus.
    followed_file: Option<(PathBuf, PathBuf)>,
    /// The UI screenshots: follows the frame's safety net had to start (a route that changes
    /// the focused tab without `note_active`).
    #[cfg(feature = "ui-shots")]
    pub(crate) late_follows: Cell<usize>,
    /// The inline Rename or New box (batch 3, chore 7), while it is open.
    pub(crate) edit: Option<crate::files_menu::TreeEdit>,
    /// What Move to Trash moved this session (where it was, where it went), the last on top:
    /// ⌘Z puts it back.
    pub(crate) trashed: Vec<(PathBuf, PathBuf)>,
    /// The scenes: "the Trash" is this folder (your own Trash is never touched), and what
    /// Reveal in Finder was asked to show.
    #[cfg(feature = "ui-shots")]
    pub(crate) fake_trash: Option<PathBuf>,
    #[cfg(feature = "ui-shots")]
    pub(crate) shot_revealed: Vec<PathBuf>,
    /// A root lookup, a refresh, and folders being listed, under way.
    pub(super) rooting: bool,
    pub(super) refreshing: bool,
    pub(super) listing: HashSet<PathBuf>,
    /// When the last refresh started; none: refresh now.
    pub(crate) refreshed: Option<Instant>,
    /// How long after it the next one starts: `REFRESH`, longer while git status fails or is
    /// slow (`back_off`).
    pub(super) wait: Duration,
    pub(super) _subscriptions: Vec<Subscription>,
}

impl FilesPanel {
    pub(crate) fn new() -> Self {
        Self {
            tree: None,
            in_repo: false,
            folder: None,
            memory: HashMap::new(),
            ignored: HashMap::new(),
            rows: Rc::default(),
            cache: RowCache::default(),
            input: None,
            focus: None,
            query: String::new(),
            scroll: UniformListScrollHandle::new(),
            reveal: None,
            followed_file: None,
            #[cfg(feature = "ui-shots")]
            late_follows: Cell::new(0),
            edit: None,
            trashed: Vec::new(),
            #[cfg(feature = "ui-shots")]
            fake_trash: None,
            #[cfg(feature = "ui-shots")]
            shot_revealed: Vec::new(),
            rooting: false,
            refreshing: false,
            listing: HashSet::new(),
            refreshed: None,
            wait: REFRESH,
            _subscriptions: Vec::new(),
        }
    }

    /// The next refresh runs at once.
    pub(crate) fn go_stale(&mut self) {
        self.refreshed = None;
    }

    /// Where row `i` of the list was last drawn: a point at its foot, a little in (⇧F10's menu
    /// goes there); none off screen or before the first frame.
    pub(crate) fn row_place(&self, i: usize) -> Option<gpui::Point<gpui::Pixels>> {
        let state = self.scroll.0.borrow();
        let b = state.base_handle.bounds();
        let y =
            b.top() + px(LIST_TOP) + state.base_handle.offset().y + px(FILE_ROW * (i as f32 + 1.0));
        (b.size.height > px(0.0) && y >= b.top() && y <= b.bottom())
            .then(|| gpui::point(b.left() + px(24.0), y))
    }

    /// The UI screenshots: show `tree` (listed, marked) as made for a terminal in a folder
    /// outside a repo; nothing is looked up there.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn show_for_shots(&mut self, tree: FileTree) {
        self.folder = Some(tree.root().to_path_buf());
        self.tree = Some(tree);
        self.reveal = Some(ScrollStrategy::Center);
    }

    /// Re-root at `root` (a repo's, `in_repo`) for a terminal at `revealed` in it: the same root
    /// keeps its tree as it is; another remembers this one's open folders (and whether it was
    /// folded away) and starts afresh (as that root was left, if it was shown before). Work
    /// under way for the old root no longer holds the new one up (its results are dropped).
    pub(super) fn rooted(&mut self, root: PathBuf, in_repo: bool, revealed: Option<PathBuf>) {
        self.in_repo = in_repo;
        if self.tree.as_ref().is_some_and(|t| t.root() == root) {
            return;
        }
        self.forget();
        let mut tree = FileTree::new(root.clone(), revealed);
        if let Some(open) = self.memory.get(&root) {
            tree.restore_expanded(open.clone());
        }
        self.tree = Some(tree);
        self.reveal = Some(ScrollStrategy::Center);
    }

    /// Follow the focused pane's file tab showing `path` (M11ac; none: no file tab has the
    /// focus). A file not followed yet under this root is revealed (`FileTree::reveal_file`),
    /// once: the folders it opened that aren't listed yet come back, to list. Otherwise none.
    pub(crate) fn follow(&mut self, path: Option<&Path>) -> Option<Vec<PathBuf>> {
        let Some(path) = path else {
            self.followed_file = None;
            return None;
        };
        let tree = self.tree.as_mut()?;
        let key = (tree.root().to_path_buf(), path.to_path_buf());
        if self.followed_file.as_ref() == Some(&key) {
            return None;
        }
        self.followed_file = Some(key);
        let before = tree.expanded_set().expanded;
        // A path spelled another way (a link in it): its real one, once per change.
        let revealed = tree.reveal_file(path)
            || std::fs::canonicalize(path).is_ok_and(|real| tree.reveal_file(&real));
        if !revealed {
            return None;
        }
        self.reveal = Some(ScrollStrategy::Nearest);
        let list = tree
            .wanted()
            .into_iter()
            .filter(|f| !before.contains(f) && !f.as_os_str().is_empty())
            .collect();
        Some(list)
    }

    /// Whether `follow(path)` would act (a read, for the frame's safety net): a tree, and a
    /// file (or none) not followed yet under its root.
    pub(crate) fn wants_follow(&self, path: Option<&Path>) -> bool {
        let Some(tree) = self.tree.as_ref() else {
            return false;
        };
        match (path, &self.followed_file) {
            (None, followed) => followed.is_some(),
            (Some(path), Some((root, file))) => root != tree.root() || file != path,
            (Some(_), None) => true,
        }
    }

    /// No tree (an SSH terminal's, or no folder): this one's memory is kept, and nothing under
    /// way for it holds a new one up.
    pub(super) fn forget(&mut self) {
        if let Some(old) = self.tree.take() {
            self.memory
                .insert(old.root().to_path_buf(), old.expanded_set());
        }
        self.ignored.clear();
        self.listing.clear();
        self.refreshing = false;
        self.wait = REFRESH;
    }

    /// Whether `folder`'s root is looked up `now`: a folder other than the last one at once;
    /// the same one again only when its lookup had no answer (no tree, nothing under way) and
    /// its wait is over.
    pub(super) fn needs_root(&self, folder: &Path, now: Instant) -> bool {
        self.folder.as_deref() != Some(folder)
            || (self.tree.is_none() && !self.rooting && due(self.refreshed, self.wait, now))
    }

    /// The root lookup had no answer at `now`: un-rooted (no tree, not the last folder's either),
    /// asked again after a longer wait (`back_off`).
    pub(super) fn unanswered(&mut self, now: Instant) {
        let wait = back_off(self.wait, false);
        self.forget();
        self.rooting = false;
        self.refreshed = Some(now);
        self.wait = wait;
    }

    /// Folders' listings for the tree at `root` (dropped if the tree has moved on). A folder
    /// git didn't answer for keeps what it ignored last.
    pub(super) fn listed(&mut self, root: &Path, listings: Vec<(PathBuf, Listed)>) {
        let Some(tree) = self.tree.as_mut().filter(|t| t.root() == root) else {
            return;
        };
        for (rel, listed) in listings {
            self.listing.remove(&rel);
            tree.relist(rel.clone(), listed.entries, listed.more);
            tree.set_nested(&rel, listed.nested);
            if let Some(ignored) = listed.ignored {
                self.ignored.insert(rel, ignored);
            }
        }
        // Once for them all.
        tree.set_ignored(self.ignored.values().flatten().cloned().collect());
    }

    /// A key or click on the tree (`key`, with the filter's text): what it asked for, and the
    /// folders to list off the UI thread. A folder the tree asks for comes with the folders
    /// under it not listed yet; one opened from its kept listing shows that at once (the tree
    /// asks for nothing) and is listed again all the same, so what changed in it while it was
    /// closed shows without waiting for the next refresh (2 s, or up to 30 s backed off).
    pub(super) fn act(
        &mut self,
        key: impl FnOnce(&mut FileTree, &str) -> Option<Want>,
    ) -> (Option<Want>, Vec<PathBuf>) {
        let Some(tree) = self.tree.as_mut() else {
            return (None, Vec::new());
        };
        let before = tree.expanded_set().expanded;
        let want = key(tree, &self.query);
        let mut list = Vec::new();
        if let Some(Want::List(rel)) = &want {
            list.push(rel.clone());
            list.extend(tree.wanted().into_iter().filter(|f| f != rel));
        }
        let mut opened: Vec<PathBuf> = tree
            .expanded_set()
            .expanded
            .into_iter()
            .filter(|f| !before.contains(f) && !list.contains(f))
            .collect();
        opened.sort();
        list.extend(opened);
        (want, list)
    }

    /// What git last said it ignores in each of `folders`, for listing them again.
    pub(super) fn last_ignored(&self, folders: &[PathBuf]) -> HashMap<PathBuf, HashSet<PathBuf>> {
        folders
            .iter()
            .filter_map(|rel| Some((rel.clone(), self.ignored.get(rel)?.clone())))
            .collect()
    }

    /// A refresh's answer for the tree at `root`: the listings, and git status's marks (none:
    /// git failed or was slow, so the marks shown stay and the next refresh waits longer,
    /// `back_off`). False, and nothing done, when the tree has moved on to another root.
    pub(super) fn apply_refresh(
        &mut self,
        root: &Path,
        listings: Vec<(PathBuf, Listed)>,
        marks: Option<HashMap<PathBuf, Mark>>,
    ) -> bool {
        // Another root's refresh may be under way since (`forget`): not this one's to end.
        let Some(tree) = self.tree.as_mut().filter(|t| t.root() == root) else {
            return false;
        };
        self.wait = back_off(self.wait, marks.is_some());
        if let Some(marks) = marks {
            tree.set_marks(marks);
        }
        self.refreshing = false;
        self.listed(root, listings);
        true
    }
}
