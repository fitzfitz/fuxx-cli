use super::*;
use crate::git_status::{DirEntry, Mark};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

fn dir(name: &str) -> DirEntry {
    DirEntry {
        name: name.into(),
        is_dir: true,
    }
}

/// A memory of these folders open, the root open.
#[test]
fn a_folders_entries_are_known_for_the_clash_check() {
    let mut t = FileTree::new(p("/w"), None);
    t.expand(p(""), vec![dir("src"), file("main.rs")], 0);
    t.expand(p("src"), vec![file("lib.rs")], 0);
    assert!(t.has_entry(Path::new(""), "main.rs"));
    assert!(t.has_entry(Path::new("src"), "lib.rs"));
    assert!(!t.has_entry(Path::new("src"), "main.rs"));
    assert!(
        !t.has_entry(Path::new("docs"), "a.md"),
        "a folder not listed"
    );
    assert!(t.is_open(Path::new("")) && t.is_open(Path::new("src")));
    t.collapse(Path::new("src"));
    assert!(!t.is_open(Path::new("src")));
    t.set_root_collapsed(true);
    assert!(!t.is_open(Path::new("")));
}

fn memory_of(folders: &[&str]) -> TreeMemory {
    TreeMemory {
        expanded: folders.iter().map(|f| p(f)).collect(),
        root_collapsed: false,
    }
}

fn file(name: &str) -> DirEntry {
    DirEntry {
        name: name.into(),
        is_dir: false,
    }
}

/// The rows as (rel, depth) for a quick look.
fn shape(rows: &[Row]) -> Vec<(String, usize)> {
    rows.iter()
        .map(|r| match r.more {
            Some(n) => (format!("… {n} more"), r.depth),
            None => (r.rel.display().to_string(), r.depth),
        })
        .collect()
}

/// A repo: src/ (main.rs, util/ (a.rs)), docs/, README.md, Cargo.toml; root and src listed.
fn tree() -> FileTree {
    let mut t = FileTree::new(p("/repo"), None);
    // Given out of order: `expand` sorts folders first, then by name in any case (the
    // panel's listings come sorted from the background; `relist` keeps their order).
    t.expand(
        p(""),
        vec![
            file("README.md"),
            dir("src"),
            file("Cargo.toml"),
            dir("docs"),
        ],
        0,
    );
    t.expand(p("src"), vec![file("main.rs"), dir("util")], 0);
    t
}

#[test]
fn rows_order_and_depth() {
    let t = tree();
    assert_eq!(
        shape(&t.rows("")),
        vec![
            ("docs".into(), 0),
            ("src".into(), 0),
            ("src/util".into(), 1),
            ("src/main.rs".into(), 1),
            ("Cargo.toml".into(), 0),
            ("README.md".into(), 0),
        ]
    );
    let rows = t.rows("");
    assert!(rows[1].is_dir && rows[1].expanded, "src is open");
    assert!(rows[0].is_dir && !rows[0].expanded, "docs is closed");
    assert!(!rows[3].is_dir && rows[3].more.is_none());
}

#[test]
fn an_unexpanded_folder_has_no_children_listed() {
    let mut t = tree();
    // util has never been expanded: nothing under it, and nothing to list for it yet.
    let rows = t.rows("");
    assert!(
        !rows
            .iter()
            .any(|r| r.rel.parent() == Some(Path::new("src/util")))
    );
    assert!(!t.wanted().contains(&p("src/util")));
    // Expanding it asks for its listing; until that comes, it's open and empty.
    assert_eq!(
        t.toggle(Path::new("src/util")),
        Some(Want::List(p("src/util")))
    );
    assert_eq!(t.wanted(), vec![p("src/util")]);
    assert!(
        !t.rows("")
            .iter()
            .any(|r| r.rel.parent() == Some(Path::new("src/util")))
    );
    t.expand(p("src/util"), vec![file("a.rs")], 0);
    assert!(t.wanted().is_empty());
    assert!(t.rows("").iter().any(|r| r.rel == p("src/util/a.rs")));
}

#[test]
fn marks_propagate_to_parents() {
    let mut t = tree();
    t.expand(p("src/util"), vec![file("a.rs"), file("b.rs")], 0);
    t.set_marks(HashMap::from([
        (p("src/util/a.rs"), Mark::Added),
        (p("src/util/b.rs"), Mark::Added),
        (p("src/main.rs"), Mark::Modified),
        (p("README.md"), Mark::Modified),
    ]));
    let mark = |rel: &str| {
        t.rows("")
            .into_iter()
            .find(|r| r.rel == p(rel))
            .and_then(|r| r.mark)
    };
    assert_eq!(mark("src/util/a.rs"), Some(Mark::Added));
    assert_eq!(mark("src/main.rs"), Some(Mark::Modified));
    // util holds only added files: added; src holds an added and a modified one: modified.
    assert_eq!(mark("src/util"), Some(Mark::Added));
    assert_eq!(mark("src"), Some(Mark::Modified));
    assert_eq!(mark("docs"), None);
    assert_eq!(mark("Cargo.toml"), None);
    // An untracked folder is one entry (`new/`, as git prints it): it and what's in it.
    let mut t = tree();
    t.expand(p("docs"), vec![dir("new")], 0);
    t.expand(p("docs/new"), vec![file("x.md")], 0);
    t.set_marks(HashMap::from([(p("docs/new/"), Mark::Added)]));
    let rows = t.rows("");
    let mark = |rel: &str| rows.iter().find(|r| r.rel == p(rel)).and_then(|r| r.mark);
    assert_eq!(mark("docs"), Some(Mark::Added));
    assert_eq!(mark("docs/new"), Some(Mark::Added));
    assert_eq!(mark("docs/new/x.md"), Some(Mark::Added));
}

#[test]
fn a_deleted_file_shows_in_its_listed_folder() {
    let mut t = tree();
    // Gone from the disk, so not in the listing: still a row, in its place, marked D.
    t.set_marks(HashMap::from([
        (p("src/lib.rs"), Mark::Deleted),
        (p("docs/gone/old.md"), Mark::Deleted),
    ]));
    let rows = t.rows("");
    assert_eq!(
        shape(&rows),
        vec![
            ("docs".into(), 0),
            ("src".into(), 0),
            ("src/util".into(), 1),
            ("src/lib.rs".into(), 1),
            ("src/main.rs".into(), 1),
            ("Cargo.toml".into(), 0),
            ("README.md".into(), 0),
        ]
    );
    assert_eq!(rows[3].mark, Some(Mark::Deleted));
    assert!(!rows[3].is_dir);
    // Its folders are marked: src (holding only it) and docs (closed) as deleted.
    assert_eq!(rows[1].mark, Some(Mark::Deleted));
    assert_eq!(rows[0].mark, Some(Mark::Deleted));
}

#[test]
fn the_filter_keeps_matching_files_plus_their_ancestors() {
    let mut t = tree();
    t.expand(
        p("src/util"),
        vec![file("Main_helpers.rs"), file("b.rs")],
        0,
    );
    // A folder listed once and then closed is still searched.
    t.collapse(Path::new("src/util"));
    assert_eq!(
        shape(&t.rows("MAIN")),
        vec![
            ("src".into(), 0),
            ("src/util".into(), 1),
            ("src/util/Main_helpers.rs".into(), 2),
            ("src/main.rs".into(), 1),
        ]
    );
    assert!(
        t.rows("MAIN")
            .iter()
            .filter(|r| r.is_dir)
            .all(|r| r.expanded)
    );
    // A folder's own name matches too; no match leaves nothing; blank is the tree.
    assert_eq!(shape(&t.rows("doc")), vec![("docs".into(), 0)]);
    assert!(t.rows("zzz").is_empty());
    assert_eq!(t.rows("  "), t.rows(""));
}

#[test]
fn the_more_row() {
    let mut t = FileTree::new(p("/big"), None);
    t.expand(p(""), vec![dir("node_modules"), file("a.js")], 0);
    t.expand(
        p("node_modules"),
        vec![dir("left-pad"), file("x.js")],
        12_345,
    );
    let rows = t.rows("");
    assert_eq!(
        shape(&rows),
        vec![
            ("node_modules".into(), 0),
            ("node_modules/left-pad".into(), 1),
            ("node_modules/x.js".into(), 1),
            ("… 12345 more".into(), 1),
            ("a.js".into(), 0),
        ]
    );
    assert!(!rows[3].is_dir);
    // Not in a filter's rows.
    assert!(t.rows("x").iter().all(|r| r.more.is_none()));
}

#[test]
fn keyboard_moves_skip_nothing_and_clamp_at_the_ends() {
    let mut t = FileTree::new(p("/big"), None);
    t.expand(p(""), vec![dir("lib"), file("a.js"), file("b.js")], 0);
    t.expand(p("lib"), vec![file("x.js")], 3);
    let shown: Vec<PathBuf> = t
        .rows("")
        .into_iter()
        .filter(|r| r.more.is_none())
        .map(|r| r.rel)
        .collect();
    assert_eq!(shown, [p("lib"), p("lib/x.js"), p("a.js"), p("b.js")]);
    // Nothing selected: down starts at the top. Then every row in turn (the `… more` row
    // is not one to select), stopping at the last.
    assert_eq!(t.selected(), None);
    let mut seen = Vec::new();
    for _ in 0..6 {
        t.select_next("");
        seen.push(t.selected().map(Path::to_path_buf).expect("selected"));
    }
    assert_eq!(
        seen,
        [
            p("lib"),
            p("lib/x.js"),
            p("a.js"),
            p("b.js"),
            p("b.js"),
            p("b.js")
        ]
    );
    for _ in 0..5 {
        t.select_prev("");
    }
    assert_eq!(t.selected(), Some(Path::new("lib")), "stops at the first");
    // Within a filter's rows.
    t.select_next("js");
    assert_eq!(t.selected(), Some(Path::new("lib/x.js")));
    t.select_next("js");
    assert_eq!(t.selected(), Some(Path::new("a.js")));
}

#[test]
fn return_opens_a_file_and_toggles_a_folder() {
    let mut t = tree();
    t.select(Path::new("src/main.rs"));
    assert_eq!(t.toggle_selected(""), Some(Want::Open(p("src/main.rs"))));
    t.select(Path::new("src"));
    assert_eq!(t.toggle_selected(""), None, "closed");
    assert!(!t.rows("").iter().any(|r| r.rel == p("src/main.rs")));
    // Open again from its kept listing: nothing to ask for (M11i).
    assert_eq!(t.toggle_selected(""), None, "open");
    assert!(t.rows("").iter().any(|r| r.rel == p("src/main.rs")));
}

#[test]
fn right_opens_then_goes_in_and_left_closes_then_goes_up() {
    let mut t = tree();
    t.select(Path::new("docs"));
    // →: a closed folder opens (asking for its listing).
    assert_eq!(t.expand_selected(""), Some(Want::List(p("docs"))));
    t.expand(p("docs"), vec![file("guide.md")], 0);
    // → on an open folder: its first row.
    assert_eq!(t.expand_selected(""), None);
    assert_eq!(t.selected(), Some(Path::new("docs/guide.md")));
    // → on a file: nothing.
    assert_eq!(t.expand_selected(""), None);
    assert_eq!(t.selected(), Some(Path::new("docs/guide.md")));
    // ← on a file: its folder; ← on an open folder: it closes; on a top-level one: stays.
    t.collapse_selected("");
    assert_eq!(t.selected(), Some(Path::new("docs")));
    t.collapse_selected("");
    assert!(!t.expanded_set().expanded.contains(Path::new("docs")));
    t.collapse_selected("");
    assert_eq!(t.selected(), Some(Path::new("docs")));
}

#[test]
fn collapse_keeps_the_children_for_a_fast_re_expand() {
    let mut t = tree();
    t.collapse(Path::new("src"));
    assert_eq!(
        shape(&t.rows("")),
        vec![
            ("docs".into(), 0),
            ("src".into(), 0),
            ("Cargo.toml".into(), 0),
            ("README.md".into(), 0),
        ]
    );
    // Opened again: its children at once, from what was listed (M11i: nothing asked for;
    // the 2 s refresh catches it up).
    assert_eq!(t.toggle(Path::new("src")), None);
    let rows = t.rows("");
    assert!(rows.iter().any(|r| r.rel == p("src/main.rs")));
    assert!(t.wanted().is_empty(), "nothing missing");
}

#[test]
fn a_new_tree_opens_and_selects_the_terminals_folder() {
    let t = FileTree::new(p("/repo"), Some(p("src/util")));
    assert_eq!(t.root(), Path::new("/repo"));
    assert_eq!(t.selected(), Some(Path::new("src/util")));
    assert_eq!(
        t.expanded_set().expanded,
        HashSet::from([p("src"), p("src/util")]),
        "it and its folders"
    );
    // What to list, outermost first: the root, then down to it.
    assert_eq!(t.wanted(), vec![p(""), p("src"), p("src/util")]);
    assert_eq!(t.open_folders(), vec![p(""), p("src"), p("src/util")]);
}

/// M11ac: a path's place under the root, by its parts: none for the root, a path outside
/// it (also one only sharing a prefix of a name), or one going up.
#[test]
fn a_path_under_the_root_is_relative_and_one_outside_is_none() {
    let root = p("/w");
    assert_eq!(
        rel_in_root(&root, Path::new("/w/src/main.rs")),
        Some(p("src/main.rs"))
    );
    assert_eq!(rel_in_root(&root, Path::new("/w")), None);
    assert_eq!(rel_in_root(&root, Path::new("/wx/a.rs")), None);
    assert_eq!(rel_in_root(&root, Path::new("/other/a.rs")), None);
    assert_eq!(rel_in_root(&root, Path::new("/w/../x/a.rs")), None);
    assert_eq!(rel_in_root(&root, Path::new("/w/./a.rs")), Some(p("a.rs")));
}

/// M11ac: the active file tab's file is revealed: selected, its folders opened (the one not
/// listed yet is wanted), other open folders left as they are. One outside the root changes
/// nothing.
#[test]
fn revealing_a_file_selects_it_and_opens_its_folders() {
    let mut t = tree();
    t.select(Path::new("Cargo.toml"));
    assert!(!t.reveal_file(Path::new("/elsewhere/x.md")));
    assert!(!t.reveal_file(Path::new("/repo")));
    assert_eq!(t.selected(), Some(Path::new("Cargo.toml")), "kept");
    let before = t.generation();
    assert!(t.reveal_file(Path::new("/repo/docs/guide/intro.md")));
    assert_ne!(t.generation(), before, "the rows change");
    assert_eq!(t.selected(), Some(Path::new("docs/guide/intro.md")));
    assert_eq!(
        t.expanded_set().expanded,
        HashSet::from([p("src"), p("docs"), p("docs/guide")])
    );
    assert_eq!(t.wanted(), vec![p("docs"), p("docs/guide")]);
    t.expand(p("docs"), vec![dir("guide")], 0);
    t.expand(p("docs/guide"), vec![file("intro.md")], 0);
    let rows = t.rows("");
    assert_eq!(
        shape(&rows)[..3],
        [
            ("docs".into(), 0),
            ("docs/guide".into(), 1),
            ("docs/guide/intro.md".into(), 2)
        ]
    );
    // A file at the top: only selected.
    assert!(t.reveal_file(Path::new("/repo/README.md")));
    assert_eq!(t.selected(), Some(Path::new("README.md")));
    assert_eq!(t.expanded_set().expanded.len(), 3);
}

#[test]
fn re_rooting_resets_the_memory_restores() {
    let mut memory: HashMap<PathBuf, TreeMemory> = HashMap::new();
    let mut t = tree();
    t.toggle(Path::new("docs"));
    t.expand(p("docs"), vec![], 0);
    // A cd into another repo: a new tree, nothing open but its root.
    memory.insert(t.root().to_path_buf(), t.expanded_set());
    let mut t = FileTree::new(p("/other"), None);
    assert!(t.expanded_set().expanded.is_empty());
    assert!(t.rows("").is_empty(), "nothing listed yet");
    assert_eq!(t.wanted(), vec![p("")]);
    // Back: what was open is open again, and listed afresh.
    memory.insert(t.root().to_path_buf(), t.expanded_set());
    t = FileTree::new(p("/repo"), None);
    t.restore_expanded(memory[Path::new("/repo")].clone());
    assert_eq!(
        t.expanded_set().expanded,
        HashSet::from([p("src"), p("docs")])
    );
    assert_eq!(t.wanted(), vec![p(""), p("docs"), p("src")]);
}

#[test]
fn open_folders_skip_those_inside_a_closed_one() {
    let mut t = tree();
    t.toggle(Path::new("src/util"));
    t.expand(p("src/util"), vec![], 0);
    t.collapse(Path::new("src"));
    // util is remembered open but can't be seen: not listed again.
    assert!(t.expanded_set().expanded.contains(Path::new("src/util")));
    assert_eq!(t.open_folders(), vec![p("")]);
}

#[test]
fn ignored_paths_are_hidden() {
    let mut t = tree();
    t.set_ignored(HashSet::from([p("docs"), p("src/main.rs")]));
    let rows: Vec<PathBuf> = t.rows("").into_iter().map(|r| r.rel).collect();
    assert_eq!(
        rows,
        [p("src"), p("src/util"), p("Cargo.toml"), p("README.md")]
    );
}

#[test]
fn ignored_entries_are_dropped_before_the_cap() {
    let mut entries: Vec<DirEntry> = (0..CAP + 5).map(|i| file(&format!("f{i:05}"))).collect();
    entries.insert(0, dir("target"));
    entries.insert(0, dir(".cache"));
    let ignored = HashSet::from([p("sub/target"), p("sub/f00000")]);
    let (shown, more) = shown_entries(Path::new("sub"), entries, &ignored, true);
    // Two ignored, so CAP + 5 + 2 − 2 left: CAP shown, 5 more.
    assert_eq!(shown.len(), CAP);
    assert_eq!(more, 5);
    assert_eq!(shown[0].name, ".cache", "a dot-folder shows in a repo");
    assert_eq!(shown[1].name, "f00001");
}

#[test]
fn outside_a_repo_dot_folders_are_hidden() {
    let entries = vec![dir(".venv"), dir("src"), file(".env"), file("a.py")];
    let (shown, more) = shown_entries(Path::new(""), entries, &HashSet::new(), false);
    let names: Vec<&str> = shown.iter().map(|e| e.name.as_str()).collect();
    // Dot files show; dot-folders (`.venv`) don't.
    assert_eq!(names, ["src", ".env", "a.py"]);
    assert_eq!(more, 0);
}

#[test]
fn names_are_compared_precomposed() {
    // "é" written decomposed (e + U+0301), as some Macs store it, and precomposed, as git
    // prints it.
    assert_eq!(nfc("caf\u{65}\u{301}.txt"), "caf\u{e9}.txt");
    assert_eq!(nfc("plain.txt"), "plain.txt");
}

#[test]
fn rows_are_built_again_only_when_the_tree_or_the_filter_changes() {
    let mut t = tree();
    let mut cache = RowCache::default();
    let first = cache.rows(&t, "");
    assert!(Rc::ptr_eq(&first, &cache.rows(&t, "")), "nothing changed");
    assert_eq!(cache.builds(), 1);
    // The selection isn't in the rows.
    t.select(Path::new("src/main.rs"));
    t.select_next("");
    assert!(Rc::ptr_eq(&first, &cache.rows(&t, "")));
    // A refresh that finds the same: still the same rows.
    t.relist(p("src"), vec![dir("util"), file("main.rs")], 0);
    t.set_marks(HashMap::new());
    t.set_ignored(HashSet::new());
    t.set_nested(Path::new("src"), HashSet::new());
    t.restore_expanded(memory_of(&["src"]));
    t.collapse(Path::new("docs")); // already closed
    assert!(
        Rc::ptr_eq(&first, &cache.rows(&t, "")),
        "a refresh with no change"
    );
    assert_eq!(cache.builds(), 1);
    // Each change builds them again: another filter, and each change to the tree.
    cache.rows(&t, "main");
    assert_eq!(cache.builds(), 2);
    let changes: [&dyn Fn(&mut FileTree); 7] = [
        &|t| {
            t.toggle(Path::new("docs"));
        },
        &|t| t.collapse(Path::new("docs")),
        &|t| t.relist(p("src"), vec![file("main.rs")], 0),
        &|t| t.set_marks(HashMap::from([(p("src/main.rs"), Mark::Modified)])),
        &|t| t.set_ignored(HashSet::from([p("README.md")])),
        &|t| t.restore_expanded(memory_of(&["docs"])),
        &|t| t.set_nested(Path::new(""), HashSet::from([p("docs")])),
    ];
    for (i, change) in changes.iter().enumerate() {
        let before = cache.rows(&t, "");
        change(&mut t);
        let after = cache.rows(&t, "");
        assert!(!Rc::ptr_eq(&before, &after), "change {i} builds them again");
    }
    // A new tree (another root) never takes an old tree's rows.
    let other = FileTree::new(p("/other"), None);
    assert!(cache.rows(&other, "").is_empty());
}

#[test]
fn a_submodule_or_nested_repo_marks_only_itself() {
    let mut t = tree();
    t.expand(p("docs"), vec![dir("sub"), dir("nest"), dir("plain")], 0);
    t.expand(p("docs/sub"), vec![file("x.rs")], 0);
    t.expand(p("docs/nest"), vec![file("y.rs")], 0);
    t.expand(p("docs/plain"), vec![file("z.md")], 0);
    // docs/sub is a submodule (` M docs/sub`), docs/nest an untracked repo inside this one
    // (`?? docs/nest/`, as git prints a plain untracked folder too): both hold a `.git`.
    t.set_nested(
        Path::new("docs"),
        HashSet::from([p("docs/sub"), p("docs/nest")]),
    );
    t.set_marks(HashMap::from([
        (p("docs/sub"), Mark::Modified),
        (p("docs/nest/"), Mark::Added),
        (p("docs/plain/"), Mark::Added),
    ]));
    let rows = t.rows("");
    let mark = |rel: &str| rows.iter().find(|r| r.rel == p(rel)).and_then(|r| r.mark);
    assert_eq!(mark("docs/sub"), Some(Mark::Modified), "its own state");
    assert_eq!(mark("docs/sub/x.rs"), None, "its contents: not this repo's");
    assert_eq!(mark("docs/nest"), Some(Mark::Added));
    assert_eq!(mark("docs/nest/y.rs"), None);
    assert_eq!(
        mark("docs/plain/z.md"),
        Some(Mark::Added),
        "an untracked folder's"
    );
    // Only an untracked folder passes its mark down: a modified one (not known to be a
    // repo) doesn't.
    let mut t = tree();
    t.expand(p("docs"), vec![dir("sub")], 0);
    t.expand(p("docs/sub"), vec![file("x.rs")], 0);
    t.set_marks(HashMap::from([(p("docs/sub"), Mark::Modified)]));
    let rows = t.rows("");
    assert_eq!(
        rows.iter()
            .find(|r| r.rel == p("docs/sub/x.rs"))
            .and_then(|r| r.mark),
        None
    );
}

#[test]
fn the_selection_stays_near_when_its_row_goes() {
    let mut t = FileTree::new(p("/big"), None);
    let root = vec![
        dir("app"),
        dir("lib"),
        file("a.js"),
        file("b.js"),
        file("c.js"),
    ];
    t.expand(p(""), root, 0);
    t.expand(p("lib"), vec![file("x.js")], 0);
    for _ in 0..3 {
        t.select_next("");
    }
    assert_eq!(t.selected(), Some(Path::new("lib/x.js")));
    // Its folder closed: the next move lands on that folder, not the top.
    t.collapse(Path::new("lib"));
    t.select_next("");
    assert_eq!(t.selected(), Some(Path::new("lib")));
    // b.js (the fourth row) gone from the disk: a move lands where it was.
    t.select_next("");
    t.select_next("");
    assert_eq!(t.selected(), Some(Path::new("b.js")));
    t.relist(
        p(""),
        vec![dir("app"), dir("lib"), file("a.js"), file("c.js")],
        0,
    );
    t.select_prev("");
    assert_eq!(
        t.selected(),
        Some(Path::new("c.js")),
        "the row now in its place"
    );
}

#[test]
fn relist_on_a_closed_folder_keeps_it_closed() {
    let mut t = tree();
    t.collapse(Path::new("src"));
    t.relist(
        p("src"),
        vec![dir("util"), file("main.rs"), file("lib.rs")],
        0,
    );
    assert!(!t.expanded_set().expanded.contains(Path::new("src")));
    assert!(
        !t.rows("")
            .iter()
            .any(|r| r.rel.starts_with("src") && r.depth > 0)
    );
}

#[test]
fn reopening_a_folder_wants_its_remembered_open_folders_too() {
    let mut t = tree();
    // util opened, then src closed before util's listing came.
    t.toggle(Path::new("src/util"));
    t.collapse(Path::new("src"));
    assert!(t.wanted().is_empty(), "util can't be seen");
    assert_eq!(t.toggle(Path::new("src")), Some(Want::List(p("src"))));
    assert_eq!(t.wanted(), vec![p("src/util")], "listed with it");
}

#[test]
fn reopening_a_listed_folder_ignores_unlisted_folders_elsewhere() {
    let mut t = tree();
    // docs opened, its listing not in yet; then src closed and opened again.
    assert_eq!(t.toggle(Path::new("docs")), Some(Want::List(p("docs"))));
    t.collapse(Path::new("src"));
    assert_eq!(t.wanted(), vec![p("docs")]);
    // src and everything under it is listed: docs is no reason to list src.
    assert_eq!(t.toggle(Path::new("src")), None);
}

#[test]
fn collapse_all_closes_every_folder_and_keeps_listings() {
    let mut t = tree();
    t.toggle(Path::new("src/util"));
    t.expand(p("src/util"), vec![file("a.rs")], 0);
    t.toggle(Path::new("docs"));
    t.expand(p("docs"), vec![file("guide.md")], 0);
    t.select(Path::new("src/util/a.rs"));
    let before = t.generation();
    t.collapse_all();
    assert_ne!(t.generation(), before, "the rows changed");
    assert!(t.expanded_set().expanded.is_empty(), "every folder closed");
    assert_eq!(
        shape(&t.rows("")),
        vec![
            ("docs".into(), 0),
            ("src".into(), 0),
            ("Cargo.toml".into(), 0),
            ("README.md".into(), 0),
        ],
        "the root stays open"
    );
    assert!(!t.root_collapsed());
    // The selection: its top-level folder.
    assert_eq!(t.selected(), Some(Path::new("src")));
    // Reopening is instant: the listings were kept, nothing to ask for.
    assert_eq!(t.toggle(Path::new("src")), None);
    assert!(t.rows("").iter().any(|r| r.rel == p("src/main.rs")));
    assert_eq!(t.toggle(Path::new("src/util")), None);
    assert!(t.rows("").iter().any(|r| r.rel == p("src/util/a.rs")));
    assert!(t.wanted().is_empty());
    // A top-level row keeps the selection; nothing open changes nothing.
    t.collapse_all();
    t.select(Path::new("README.md"));
    let before = t.generation();
    t.collapse_all();
    assert_eq!(t.selected(), Some(Path::new("README.md")));
    assert_eq!(t.generation(), before, "nothing to close");
}

#[test]
fn a_collapsed_root_shows_no_rows() {
    let mut t = tree();
    assert!(!t.root_collapsed(), "open at first");
    let before = t.generation();
    t.set_root_collapsed(true);
    assert!(t.root_collapsed());
    assert_ne!(t.generation(), before, "the rows changed");
    assert!(t.rows("").is_empty());
    assert!(t.rows("main").is_empty(), "nor with a filter");
    // Keys find nothing to move to or open.
    t.select_next("");
    assert_eq!(t.toggle_selected(""), None);
    // Its folders stay as they were: open again, the same rows.
    t.set_root_collapsed(false);
    assert_eq!(t.rows(""), tree().rows(""));
    let before = t.generation();
    t.set_root_collapsed(false);
    assert_eq!(t.generation(), before, "the same changes nothing");
}

#[test]
fn the_memory_carries_a_collapsed_root() {
    let mut t = tree();
    t.set_root_collapsed(true);
    let memory = t.expanded_set();
    assert_eq!(
        memory,
        TreeMemory {
            expanded: HashSet::from([p("src")]),
            root_collapsed: true
        }
    );
    let mut again = FileTree::new(p("/repo"), None);
    again.restore_expanded(memory);
    assert!(again.root_collapsed());
    assert_eq!(again.expanded_set().expanded, HashSet::from([p("src")]));
}

#[test]
fn sorting_entries_puts_folders_first_then_names_in_any_case() {
    let mut entries = vec![file("b.rs"), dir("Zed"), file("A.rs"), dir("api")];
    sort_entries(&mut entries);
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["api", "Zed", "A.rs", "b.rs"]);
}
