//! The Files panel's tree (M11g): what's listed, what's open, what's selected, and the git
//! marks, as rows to draw. Pure: the panel (`right_sidebar`) lists folders and runs git off the
//! UI thread and hands the results in.
//!
//! - Rooted at the repo's top folder, or outside a repo at the terminal's folder; paths are
//!   relative to the root (`""` is the root, never a row; open unless the panel's header folds
//!   it away, M11i: then no rows at all).
//! - Lazy: a folder's children are rows only once it's been listed (`expand`); closing it keeps
//!   the listing, so opening it again shows them at once (also after `collapse_all`, which
//!   closes every folder). Each listing is capped (`CAP`, by the panel, after hiding ignored
//!   entries: `shown_entries`); a capped one ends in a `… N more` row.
//! - Folders first, then files, each by name in any case.
//! - Marks (`git status`): on a file, and on each folder holding marked files (the same mark, or
//!   Modified when they differ). A file under an untracked folder (one entry, `new/`) is Added.
//!   A deleted file, gone from the disk, still shows as a row in its listed folder.
//! - The filter: rows whose name holds the text in any case, with their folders, from every
//!   folder listed so far (open or not).
//! - A nested repo or submodule (a folder holding a `.git`, `set_nested`) is marked by its own
//!   state only; what's inside it isn't this repo's to mark.
//! - Every change that can change the rows moves the tree's `generation` on; `RowCache` builds
//!   the rows again only then (or for another filter), not on every frame.

use fuxx_ui::components::list::{self, Ends, FromNone, StepRule};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use fuxx_git::status::{DirEntry, Mark};

/// The most entries a folder lists; past them, a `… N more` row.
pub const CAP: usize = 10_000;

/// One row of the tree as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The entry's path from the root; for a `… N more` row, its folder's.
    pub rel: PathBuf,
    /// 0 for the root's entries.
    pub depth: usize,
    pub is_dir: bool,
    /// A folder showing its children.
    pub expanded: bool,
    pub mark: Option<Mark>,
    /// A `… N more` row: how many entries its folder left out.
    pub more: Option<usize>,
}

/// What the panel does after a key or a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    /// List this folder (it was opened).
    List(PathBuf),
    /// Open this file in a tab.
    Open(PathBuf),
}

/// A folder's listing: its shown entries and how many it left out.
#[derive(PartialEq)]
struct Listing {
    entries: Vec<DirEntry>,
    more: usize,
}

/// A generation no tree has had: unique across trees, so rows cached for one tree are never
/// taken for another's.
fn next_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A tree's rows for a filter, built again only when the tree's generation or the filter
/// changed (the selection isn't in them).
#[derive(Default)]
pub struct RowCache {
    key: Option<(u64, String)>,
    rows: Rc<Vec<Row>>,
    builds: usize,
}

impl RowCache {
    pub fn rows(&mut self, tree: &FileTree, filter: &str) -> Rc<Vec<Row>> {
        let fresh = self
            .key
            .as_ref()
            .is_some_and(|(generation, f)| *generation == tree.generation && f == filter);
        if !fresh {
            self.rows = Rc::new(tree.rows(filter));
            self.key = Some((tree.generation, filter.to_string()));
            self.builds += 1;
        }
        self.rows.clone()
    }

    /// How many times the rows were built.
    #[cfg(test)]
    pub fn builds(&self) -> usize {
        self.builds
    }
}

/// Folders first, then files, each by name in any case (then as written, for a stable order).
pub fn sort_entries(entries: &mut [DirEntry]) {
    entries.sort_by_cached_key(|e| (!e.is_dir, e.name.to_lowercase(), e.name.clone()));
}

/// What the panel remembers of a root for the run, to show it again as it was left.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeMemory {
    /// The open folders.
    pub expanded: HashSet<PathBuf>,
    /// The root folded away in the header.
    pub root_collapsed: bool,
}

pub struct FileTree {
    root: PathBuf,
    listings: HashMap<PathBuf, Listing>,
    /// The open folders (never the root: it is open unless `root_collapsed`).
    expanded: HashSet<PathBuf>,
    /// The root folded away in the panel's header (M11i): no rows at all.
    root_collapsed: bool,
    /// git's marks by path, and each folder's from what it holds.
    marks: HashMap<PathBuf, Mark>,
    folder_marks: HashMap<PathBuf, Mark>,
    /// The deleted files (gone from the disk) by folder: rows all the same.
    deleted: HashMap<PathBuf, Vec<PathBuf>>,
    /// Paths git ignores, never shown.
    ignored: HashSet<PathBuf>,
    /// Nested repos and submodules, by the folder they're in.
    nested: HashMap<PathBuf, HashSet<PathBuf>>,
    selected: Option<PathBuf>,
    /// Where the selection was last moved to among the rows: where a move starts when the
    /// selected row has gone and none of its folders shows.
    selected_at: Option<usize>,
    /// Moved on by every change to what the rows show (`RowCache`).
    generation: u64,
}

/// `p` rebuilt from its parts, so `new/` (as git prints a folder) and `new` are one key.
fn key(p: &Path) -> PathBuf {
    p.components().collect()
}

/// A folder's mark from two of its files': the same, or Modified when they differ.
fn combine(a: Mark, b: Mark) -> Mark {
    if a == b { a } else { Mark::Modified }
}

/// `name` precomposed (NFC), as git prints names on macOS; a name read from the disk may be
/// decomposed. ASCII is left as it is. (Foundation's own normalising, in a pool of its own: it
/// runs on the background executor's threads.)
pub fn nfc(name: &str) -> String {
    if name.is_ascii() {
        return name.to_string();
    }
    objc2::rc::autoreleasepool(|_| {
        objc2_foundation::NSString::from_str(name)
            .precomposedStringWithCanonicalMapping()
            .to_string()
    })
}

/// Folder `rel`'s `entries` as the tree shows them: without `.git`, what git ignores
/// (`ignored`, paths from the root) and, outside a repo, dot-folders; then at most `CAP`, with
/// how many were left out. Hidden ones go before the cap, so they never take its places.
pub fn shown_entries(
    rel: &Path,
    entries: Vec<DirEntry>,
    ignored: &HashSet<PathBuf>,
    in_repo: bool,
) -> (Vec<DirEntry>, usize) {
    let mut shown: Vec<DirEntry> = entries
        .into_iter()
        .filter(|e| e.name != ".git")
        .filter(|e| in_repo || !(e.is_dir && e.name.starts_with('.')))
        .filter(|e| !ignored.contains(&rel.join(&e.name)))
        .collect();
    let more = shown.len().saturating_sub(CAP);
    shown.truncate(CAP);
    (shown, more)
}

/// `path`'s place under `root`, by their parts (M11ac): none for the root itself, a path
/// outside it, or one with a `..`.
pub fn rel_in_root(root: &Path, path: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let rel = path.strip_prefix(root).ok()?;
    let rel: PathBuf = rel
        .components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect();
    let up = rel.components().any(|c| !matches!(c, Component::Normal(_)));
    (!up && !rel.as_os_str().is_empty()).then_some(rel)
}

impl FileTree {
    /// A tree at `root`, nothing listed yet. `revealed` (from the root): the terminal's folder,
    /// opened with its folders and selected.
    pub fn new(root: PathBuf, revealed: Option<PathBuf>) -> Self {
        let revealed = revealed
            .map(|r| key(&r))
            .filter(|r| !r.as_os_str().is_empty());
        let expanded = revealed
            .iter()
            .flat_map(|r| r.ancestors())
            .filter(|a| !a.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        Self {
            root,
            listings: HashMap::new(),
            expanded,
            root_collapsed: false,
            marks: HashMap::new(),
            folder_marks: HashMap::new(),
            deleted: HashMap::new(),
            ignored: HashSet::new(),
            nested: HashMap::new(),
            selected: revealed,
            selected_at: None,
            generation: next_generation(),
        }
    }

    /// The rows may have changed.
    fn changed(&mut self) {
        self.generation = next_generation();
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Moved on by every change to what the rows show: a caller can tell whether an update
    /// changed anything to draw.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Folder `rel` is open, listing `entries` (`more` left out). (The panel opens folders with
    /// `toggle` and hands listings in with `relist`, so one closed while it was listed stays
    /// closed.)
    /// `entries` are sorted here (`sort_entries`).
    #[cfg(any(test, feature = "ui-shots"))]
    pub fn expand(&mut self, rel: PathBuf, mut entries: Vec<DirEntry>, more: usize) {
        let rel = key(&rel);
        if !rel.as_os_str().is_empty() && self.expanded.insert(rel.clone()) {
            self.changed();
        }
        sort_entries(&mut entries);
        self.relist(rel, entries, more);
    }

    /// Folder `rel`'s listing again (a refresh), in the order given (the panel sorts it off the
    /// UI thread): open or closed as it was. The same listing changes nothing.
    pub fn relist(&mut self, rel: PathBuf, entries: Vec<DirEntry>, more: usize) {
        let listing = Listing { entries, more };
        let rel = key(&rel);
        if self.listings.get(&rel) != Some(&listing) {
            self.listings.insert(rel, listing);
            self.changed();
        }
    }

    /// Whether folder `rel`'s listing (as last read) has an entry called `name`: the Rename and
    /// New boxes' clash check (batch 3, chore 7), from what the tree holds, not the disk.
    pub fn has_entry(&self, rel: &Path, name: &str) -> bool {
        let name = nfc(name);
        self.listings
            .get(&key(rel))
            .is_some_and(|l| l.entries.iter().any(|e| e.name == name))
    }

    /// Whether folder `rel` shows its children (the root does unless folded away).
    pub fn is_open(&self, rel: &Path) -> bool {
        let rel = key(rel);
        if rel.as_os_str().is_empty() {
            !self.root_collapsed
        } else {
            self.expanded.contains(&rel)
        }
    }

    /// Close folder `rel`; its listing is kept for opening it again.
    pub fn collapse(&mut self, rel: &Path) {
        if self.expanded.remove(&key(rel)) {
            self.changed();
        }
    }

    /// Open folder `rel` if closed, else close it. Opening asks for its listing only when
    /// something under it isn't listed yet: a kept listing shows at once (M11i: as after
    /// `collapse_all`), and the panel's 2 s refresh catches it up.
    pub fn toggle(&mut self, rel: &Path) -> Option<Want> {
        let rel = key(rel);
        if rel.as_os_str().is_empty() {
            return None;
        }
        self.changed();
        if self.expanded.remove(&rel) {
            return None;
        }
        self.expanded.insert(rel.clone());
        let listed =
            self.listings.contains_key(&rel) && !self.wanted().iter().any(|w| w.starts_with(&rel));
        (!listed).then_some(Want::List(rel))
    }

    /// Close every folder (their listings kept, so opening one again is instant); the root
    /// stays as it is. The selection moves to its top-level folder (a top-level row keeps it).
    pub fn collapse_all(&mut self) {
        if let Some(top) = self
            .selected
            .as_ref()
            .and_then(|s| s.components().next())
            .map(|c| PathBuf::from(c.as_os_str()))
        {
            self.selected = Some(top);
            self.selected_at = None;
        }
        if !self.expanded.is_empty() {
            self.expanded.clear();
            self.changed();
        }
    }

    /// Fold the root away (no rows at all) or show it again, its folders as they were.
    pub fn set_root_collapsed(&mut self, collapsed: bool) {
        if self.root_collapsed != collapsed {
            self.root_collapsed = collapsed;
            self.changed();
        }
    }

    pub fn root_collapsed(&self) -> bool {
        self.root_collapsed
    }

    /// git's marks (paths from the root, as `git_status::status` gives them). The same marks
    /// change nothing.
    pub fn set_marks(&mut self, marks: HashMap<PathBuf, Mark>) {
        let marks: HashMap<PathBuf, Mark> = marks.into_iter().map(|(p, m)| (key(&p), m)).collect();
        if marks == self.marks {
            return;
        }
        self.marks = marks;
        self.folder_marks.clear();
        self.deleted.clear();
        for (path, &mark) in &self.marks {
            if mark == Mark::Deleted
                && let Some(folder) = path.parent()
            {
                let files = self.deleted.entry(folder.to_path_buf()).or_default();
                files.push(path.clone());
            }
            for folder in path.ancestors().skip(1) {
                if folder.as_os_str().is_empty() {
                    break;
                }
                let entry = self
                    .folder_marks
                    .entry(folder.to_path_buf())
                    .or_insert(mark);
                *entry = combine(*entry, mark);
            }
        }
        self.changed();
    }

    /// Paths (from the root) git ignores: never rows, whatever a listing says. The same set
    /// changes nothing.
    pub fn set_ignored(&mut self, ignored: HashSet<PathBuf>) {
        let ignored: HashSet<PathBuf> = ignored.iter().map(|p| key(p)).collect();
        if ignored != self.ignored {
            self.ignored = ignored;
            self.changed();
        }
    }

    /// The nested repos and submodules (folders holding a `.git`, paths from the root) directly
    /// in `folder`, as its listing found them.
    pub fn set_nested(&mut self, folder: &Path, repos: HashSet<PathBuf>) {
        let folder = key(folder);
        let repos: HashSet<PathBuf> = repos.iter().map(|p| key(p)).collect();
        let before = self.nested.get(&folder);
        if before.map_or(repos.is_empty(), |b| *b == repos) {
            return;
        }
        if repos.is_empty() {
            self.nested.remove(&folder);
        } else {
            self.nested.insert(folder, repos);
        }
        self.changed();
    }

    /// Whether `rel` is a nested repo or submodule.
    fn is_nested(&self, rel: &Path) -> bool {
        rel.parent()
            .and_then(|folder| self.nested.get(folder))
            .is_some_and(|repos| repos.contains(rel))
    }

    /// The open folders and whether the root is folded away, for remembering this root's
    /// (`restore_expanded`).
    pub fn expanded_set(&self) -> TreeMemory {
        TreeMemory {
            expanded: self.expanded.clone(),
            root_collapsed: self.root_collapsed,
        }
    }

    /// Open what was open when this root was last shown, and fold the root away if it was.
    pub fn restore_expanded(&mut self, memory: TreeMemory) {
        let before = self.expanded.len();
        self.expanded.extend(memory.expanded);
        if self.expanded.len() != before {
            self.changed();
        }
        self.set_root_collapsed(memory.root_collapsed);
    }

    /// The folders whose children can be seen: the root, and each open folder whose folders are
    /// all open, outermost first (by path).
    pub fn open_folders(&self) -> Vec<PathBuf> {
        let mut open: Vec<PathBuf> = self
            .expanded
            .iter()
            .filter(|f| {
                f.ancestors()
                    .skip(1)
                    .filter(|a| !a.as_os_str().is_empty())
                    .all(|a| self.expanded.contains(a))
            })
            .cloned()
            .collect();
        open.push(PathBuf::new());
        open.sort();
        open
    }

    /// The open folders not listed yet: to list.
    pub fn wanted(&self) -> Vec<PathBuf> {
        self.open_folders()
            .into_iter()
            .filter(|f| !self.listings.contains_key(f))
            .collect()
    }

    /// Reveal file `path` (M11ac: the active file tab's): selected, its folders opened (those
    /// not listed yet are then `wanted`). False, and nothing changed, when it isn't under the
    /// root (`rel_in_root`).
    pub fn reveal_file(&mut self, path: &Path) -> bool {
        let Some(rel) = rel_in_root(&self.root, path) else {
            return false;
        };
        for folder in rel.ancestors().skip(1) {
            if !folder.as_os_str().is_empty() {
                self.expanded.insert(folder.to_path_buf());
            }
        }
        self.selected = Some(rel);
        self.selected_at = None;
        self.changed();
        true
    }

    pub fn selected(&self) -> Option<&Path> {
        self.selected.as_deref()
    }

    pub fn select(&mut self, rel: &Path) {
        self.selected = Some(key(rel));
        self.selected_at = None;
    }

    /// The row after the selected one (the first with none); the last stays put.
    pub fn select_next(&mut self, filter: &str) {
        self.select_by(filter, 1);
    }

    /// The row before the selected one (the first with none); the first stays put.
    pub fn select_prev(&mut self, filter: &str) {
        self.select_by(filter, -1);
    }

    /// Every row in turn but the `… N more` ones, which aren't entries.
    fn select_by(&mut self, filter: &str, delta: isize) {
        let rows: Vec<Row> = self
            .rows(filter)
            .into_iter()
            .filter(|r| r.more.is_none())
            .collect();
        if rows.is_empty() {
            return;
        }
        let at = self
            .selected
            .as_ref()
            .and_then(|s| rows.iter().position(|r| &r.rel == s));
        let last = rows.len() - 1;
        let to = match at {
            Some(at) => {
                let rule = StepRule {
                    ends: Ends::Clamp,
                    from_none: FromNone::First,
                    selectable: None,
                };
                list::step(Some(at), rows.len(), delta as i32, &rule).unwrap_or(0)
            }
            // Its row has gone (its folder closed, the file deleted, the filter): its nearest
            // folder that shows, else the row now where it was; the top only with neither.
            None => self
                .selected
                .iter()
                .flat_map(|s| s.ancestors().skip(1))
                .find_map(|a| rows.iter().position(|r| r.rel == a))
                .or(self.selected_at.map(|i| i.min(last)))
                .unwrap_or(0),
        };
        self.selected = Some(rows[to].rel.clone());
        self.selected_at = Some(to);
    }

    /// The selected row as shown with `filter`.
    fn selected_row(&self, filter: &str) -> Option<Row> {
        let selected = self.selected.as_ref()?;
        self.rows(filter)
            .into_iter()
            .find(|r| r.more.is_none() && &r.rel == selected)
    }

    /// Return: open the selected file, or open or close the selected folder.
    pub fn toggle_selected(&mut self, filter: &str) -> Option<Want> {
        let row = self.selected_row(filter)?;
        if row.is_dir {
            self.toggle(&row.rel)
        } else {
            Some(Want::Open(row.rel))
        }
    }

    /// →: a closed folder opens; an open one selects its first row.
    pub fn expand_selected(&mut self, filter: &str) -> Option<Want> {
        let row = self.selected_row(filter)?;
        if !row.is_dir {
            return None;
        }
        if !row.expanded {
            return self.toggle(&row.rel);
        }
        let rows = self.rows(filter);
        let at = rows
            .iter()
            .position(|r| r.rel == row.rel && r.more.is_none())?;
        if let Some(child) = rows
            .get(at + 1)
            .filter(|r| r.depth > row.depth && r.more.is_none())
        {
            self.selected = Some(child.rel.clone());
        }
        None
    }

    /// ←: an open folder closes; anything else selects its folder (none for the root's own).
    pub fn collapse_selected(&mut self, filter: &str) {
        let Some(row) = self.selected_row(filter) else {
            return;
        };
        if row.is_dir && row.expanded && self.expanded.contains(&row.rel) {
            self.collapse(&row.rel);
            return;
        }
        if let Some(parent) = row.rel.parent().filter(|p| !p.as_os_str().is_empty()) {
            self.selected = Some(parent.to_path_buf());
        }
    }

    /// The rows to draw: the open tree, or with a `filter` (any case, blank for none) the
    /// matching entries and their folders; none while the root is folded away.
    pub fn rows(&self, filter: &str) -> Vec<Row> {
        let needle = filter.trim().to_lowercase();
        let mut out = Vec::new();
        if self.root_collapsed {
            return out;
        }
        if needle.is_empty() {
            self.walk(Path::new(""), 0, &mut out);
        } else {
            self.matching(Path::new(""), 0, &needle, &mut out);
        }
        out
    }

    /// Folder `dir`'s children as (path, is a folder): its listing without the ignored, plus
    /// its deleted files (gone from the disk), in order. None when it isn't listed.
    fn children(&self, dir: &Path) -> Option<Vec<(PathBuf, bool)>> {
        let listing = self.listings.get(dir)?;
        let mut children: Vec<(PathBuf, bool)> = listing
            .entries
            .iter()
            .map(|e| (dir.join(&e.name), e.is_dir))
            .filter(|(rel, _)| !self.ignored.contains(rel))
            .collect();
        let deleted: Vec<(PathBuf, bool)> = self
            .deleted
            .get(dir)
            .into_iter()
            .flatten()
            .filter(|path| !children.iter().any(|(rel, _)| rel == *path))
            .map(|path| (path.clone(), false))
            .collect();
        if !deleted.is_empty() {
            children.extend(deleted);
            children.sort_by_cached_key(|(rel, is_dir)| {
                let name = rel.file_name().unwrap_or_default().to_string_lossy();
                (!is_dir, name.to_lowercase(), name.into_owned())
            });
        }
        Some(children)
    }

    /// Entry `rel`'s mark: its own; a folder's from what it holds; else Added when it is in an
    /// untracked folder (git lists only the folder, `new/`). None inside a nested repo or
    /// submodule: its own state isn't this repo's (`set_nested`), and a modified submodule's
    /// ` M sub` isn't passed down.
    fn mark_of(&self, rel: &Path, is_dir: bool) -> Option<Mark> {
        let mut folders = rel.ancestors().skip(1);
        if folders.clone().any(|a| self.is_nested(a)) {
            return None;
        }
        let own = self
            .marks
            .get(rel)
            .or_else(|| is_dir.then(|| self.folder_marks.get(rel)).flatten());
        own.copied().or_else(|| {
            folders
                .find_map(|a| self.marks.get(a))
                .filter(|&&m| m == Mark::Added)
                .copied()
        })
    }

    fn row(&self, rel: PathBuf, depth: usize, is_dir: bool, expanded: bool) -> Row {
        let mark = self.mark_of(&rel, is_dir);
        Row {
            rel,
            depth,
            is_dir,
            expanded,
            mark,
            more: None,
        }
    }

    fn walk(&self, dir: &Path, depth: usize, out: &mut Vec<Row>) {
        let Some(children) = self.children(dir) else {
            return;
        };
        for (rel, is_dir) in children {
            let open = is_dir && self.expanded.contains(&rel);
            out.push(self.row(rel.clone(), depth, is_dir, open));
            if open {
                self.walk(&rel, depth + 1, out);
            }
        }
        let more = self.listings.get(dir).map_or(0, |l| l.more);
        if more > 0 {
            out.push(Row {
                rel: dir.to_path_buf(),
                depth,
                is_dir: false,
                expanded: false,
                mark: None,
                more: Some(more),
            });
        }
    }

    /// `dir`'s matching rows into `out`; whether there were any.
    fn matching(&self, dir: &Path, depth: usize, needle: &str, out: &mut Vec<Row>) -> bool {
        let Some(children) = self.children(dir) else {
            return false;
        };
        let start = out.len();
        for (rel, is_dir) in children {
            let name = rel.file_name().unwrap_or_default().to_string_lossy();
            let hit = name.to_lowercase().contains(needle);
            if !is_dir {
                if hit {
                    out.push(self.row(rel, depth, false, false));
                }
                continue;
            }
            let mut inner = Vec::new();
            let held = self.matching(&rel, depth + 1, needle, &mut inner);
            if hit || held {
                out.push(self.row(rel, depth, true, held));
                out.extend(inner);
            }
        }
        out.len() > start
    }
}

#[cfg(test)]
#[path = "file_tree_tests.rs"]
mod tests;
