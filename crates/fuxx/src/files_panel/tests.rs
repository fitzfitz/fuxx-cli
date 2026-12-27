use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use fuxx_git::status::{DirEntry, Mark};
use fuxx_ui::theme::tokens::MARK_MIN;
use gpui::ScrollStrategy;

use super::refresh::Listed;
use super::rows::{INDENT, MarkLook, RowInks, guides, mark_look};
use super::state::FilesPanel;
use super::*;
use crate::file_tree::Want;
use crate::right_sidebar::REFRESH;
use fuxx_ui::components::panel_kit::{
    EDGE, HEADER, HEADER_BUTTON, HEADER_ICON, ICON, NAME, PILL_INSET, PILL_PAD, PILL_RADIUS, SMALL,
    TEXT, TITLE, TITLE_PAD, mark_color,
};

fn entry(name: &str, is_dir: bool) -> DirEntry {
    DirEntry {
        name: name.into(),
        is_dir,
    }
}

fn mark_of(files: &FilesPanel, rel: &str) -> Option<Mark> {
    let tree = files.tree.as_ref().unwrap();
    tree.rows("")
        .into_iter()
        .find(|r| r.rel == Path::new(rel))
        .and_then(|r| r.mark)
}

fn shown(files: &FilesPanel) -> Vec<String> {
    let tree = files.tree.as_ref().unwrap();
    tree.rows("")
        .into_iter()
        .map(|r| r.rel.display().to_string())
        .collect()
}

/// A folder's root lookup that got no answer leaves it un-rooted: it is asked again on a
/// later tick, each time waiting longer (`back_off`: 4, 8 … s); another folder at once.
#[test]
fn files_asks_for_an_unanswered_root_again_backing_off() {
    let folder = Path::new("/w/app/src");
    let s = Duration::from_secs;
    let now = Instant::now();
    let mut files = FilesPanel::new();
    assert!(files.needs_root(folder, now), "a new folder at once");
    files.folder = Some(folder.to_path_buf());
    files.rooting = true;
    assert!(!files.needs_root(folder, now), "under way");
    files.unanswered(now);
    assert!(!files.rooting);
    assert!(files.tree.is_none(), "un-rooted");
    assert!(!files.needs_root(folder, now + s(3)));
    assert!(
        files.needs_root(folder, now + s(4)),
        "asked again after 4 s"
    );
    files.rooting = true;
    files.unanswered(now + s(4));
    assert!(!files.needs_root(folder, now + s(11)));
    assert!(files.needs_root(folder, now + s(12)), "then after 8 s");
    assert!(files.needs_root(Path::new("/w/other"), now + s(2)));
    // Answered: rooted, not asked again for this folder.
    files.rooted(PathBuf::from("/w/app"), true, Some(PathBuf::from("src")));
    assert!(!files.needs_root(folder, now + s(60)));
}

#[test]
fn a_failed_git_answer_keeps_the_last_marks_and_ignored_files() {
    let root = PathBuf::from("/repo");
    let mut files = FilesPanel::new();
    files.rooted(root.clone(), true, None);
    let good = Listed {
        entries: vec![entry("a.rs", false)],
        more: 0,
        ignored: Some(HashSet::from([PathBuf::from("target")])),
        nested: HashSet::new(),
    };
    let marks = HashMap::from([(PathBuf::from("a.rs"), Mark::Modified)]);
    files.refreshing = true;
    assert!(files.apply_refresh(&root, vec![(PathBuf::new(), good)], Some(marks)));
    assert_eq!(mark_of(&files, "a.rs"), Some(Mark::Modified));
    assert_eq!(files.wait, REFRESH);
    // git timed out on both: the listing shows `target` (unfiltered), status said nothing.
    let failed = Listed {
        entries: vec![entry("target", true), entry("a.rs", false)],
        more: 0,
        ignored: None,
        nested: HashSet::new(),
    };
    files.refreshing = true;
    assert!(files.apply_refresh(&root, vec![(PathBuf::new(), failed)], None));
    assert!(!files.refreshing);
    assert_eq!(mark_of(&files, "a.rs"), Some(Mark::Modified), "marks kept");
    assert_eq!(shown(&files), ["a.rs"], "target stays hidden");
    assert_eq!(files.wait, Duration::from_secs(4), "backed off");
    // A good answer again: applied, and the wait is 2 s again.
    assert!(files.apply_refresh(&root, Vec::new(), Some(HashMap::new())));
    assert_eq!(mark_of(&files, "a.rs"), None);
    assert_eq!(files.wait, REFRESH);
    // Another root's answer is dropped.
    assert!(!files.apply_refresh(Path::new("/other"), Vec::new(), None));
    assert_eq!(files.wait, REFRESH);
}

/// Opening a folder by click, → or Return shows its kept listing at once and lists it
/// again in the background (the tree asks for nothing: Task 6 review), so a file made in
/// it while it was closed shows.
#[test]
fn opening_a_folder_with_a_kept_listing_lists_it_again() {
    let mut files = FilesPanel::new();
    files.rooted(PathBuf::from("/repo"), true, None);
    let tree = files.tree.as_mut().unwrap();
    tree.relist(
        PathBuf::new(),
        vec![entry("docs", true), entry("src", true)],
        0,
    );
    tree.toggle(Path::new("src"));
    tree.relist(PathBuf::from("src"), vec![entry("main.rs", false)], 0);
    tree.collapse(Path::new("src"));
    // Opened again (a click): no Want, its rows at once, and a re-list of it.
    let (want, list) = files.act(|tree, _| tree.toggle(Path::new("src")));
    assert_eq!(want, None);
    assert_eq!(list, vec![PathBuf::from("src")]);
    assert_eq!(shown(&files), ["docs", "src", "src/main.rs"]);
    // Closed (Return): nothing to list.
    let (want, list) = files.act(|tree, _| tree.toggle(Path::new("src")));
    assert_eq!((want, list), (None, vec![]));
    // → on it: opened again, listed again.
    files.tree.as_mut().unwrap().select(Path::new("src"));
    let (_, list) = files.act(|tree, query| tree.expand_selected(query));
    assert_eq!(list, vec![PathBuf::from("src")]);
    // A folder never listed: the tree asks, and it is listed once.
    let (want, list) = files.act(|tree, _| tree.toggle(Path::new("docs")));
    assert_eq!(want, Some(Want::List(PathBuf::from("docs"))));
    assert_eq!(list, vec![PathBuf::from("docs")]);
    // A move opens nothing: nothing to list.
    let (want, list) = files.act(|tree, query| {
        tree.select_next(query);
        None
    });
    assert_eq!((want, list), (None, vec![]));
}

#[test]
fn a_collapsed_root_is_remembered_across_a_re_root() {
    let (repo, other) = (PathBuf::from("/repo"), PathBuf::from("/other"));
    let mut files = FilesPanel::new();
    files.rooted(repo.clone(), true, Some(PathBuf::from("src")));
    files.tree.as_mut().unwrap().set_root_collapsed(true);
    // A cd elsewhere: that root starts open.
    files.rooted(other.clone(), true, None);
    assert!(!files.tree.as_ref().unwrap().root_collapsed());
    // Back: collapsed as it was left, its folders remembered too.
    files.rooted(repo, true, None);
    let tree = files.tree.as_ref().unwrap();
    assert!(tree.root_collapsed());
    assert!(tree.expanded_set().expanded.contains(Path::new("src")));
    assert!(tree.rows("").is_empty());
    // And the other root comes back open.
    files.rooted(other, true, None);
    assert!(!files.tree.as_ref().unwrap().root_collapsed());
}

/// M11ac: the panel follows the focused pane's file tab: a new one (or the same one after
/// a terminal had the focus) is revealed once, with its unlisted folders to list; while it
/// stays, the tree is left to the keys and clicks; a terminal focused keeps the selection;
/// a file outside the root changes nothing.
#[test]
fn files_follows_the_active_file_tab_once_per_change() {
    let mut files = FilesPanel::new();
    let (repo, src) = (PathBuf::from("/repo"), PathBuf::from("src"));
    files.rooted(repo, true, Some(src.clone()));
    let tree = |f: &FilesPanel| f.tree.as_ref().unwrap().selected().map(Path::to_path_buf);
    assert_eq!(files.follow(None), None);
    assert_eq!(tree(&files), Some(src.clone()));
    let guide = Path::new("/repo/docs/guide.md");
    files.reveal = None;
    assert_eq!(files.follow(Some(guide)), Some(vec![PathBuf::from("docs")]));
    assert_eq!(tree(&files), Some(PathBuf::from("docs/guide.md")));
    assert_eq!(files.reveal, Some(ScrollStrategy::Nearest));
    // Still the same tab: the tree is the user's (a key moved the selection).
    files.tree.as_mut().unwrap().select(Path::new("src"));
    assert_eq!(files.follow(Some(guide)), None);
    assert_eq!(tree(&files), Some(src.clone()));
    // A terminal: the selection stays. Back to the file: revealed again.
    assert_eq!(files.follow(None), None);
    assert_eq!(tree(&files), Some(src.clone()));
    assert!(files.follow(Some(guide)).is_some());
    assert_eq!(tree(&files), Some(PathBuf::from("docs/guide.md")));
    // Outside the root: nothing.
    assert_eq!(files.follow(Some(Path::new("/elsewhere/x.md"))), None);
    assert_eq!(tree(&files), Some(PathBuf::from("docs/guide.md")));
}

/// Review fix: the frame only asks whether a follow is due (`wants_follow`, a read); the
/// follow itself runs outside the frame. Due for a file (or none) not yet followed under
/// this root; never without a tree.
#[test]
fn a_follow_is_due_only_for_a_change() {
    let mut files = FilesPanel::new();
    let guide = Path::new("/repo/docs/guide.md");
    assert!(!files.wants_follow(Some(guide)), "no tree yet");
    files.rooted(PathBuf::from("/repo"), true, None);
    assert!(
        !files.wants_follow(None),
        "nothing followed, nothing focused"
    );
    assert!(files.wants_follow(Some(guide)));
    files.follow(Some(guide));
    assert!(!files.wants_follow(Some(guide)), "followed");
    assert!(files.wants_follow(None), "a terminal now");
    files.follow(Some(Path::new("/elsewhere/x.md")));
    assert!(
        !files.wants_follow(Some(Path::new("/elsewhere/x.md"))),
        "outside: settled"
    );
    files.rooted(PathBuf::from("/other"), true, None);
    assert!(
        files.wants_follow(Some(Path::new("/elsewhere/x.md"))),
        "a new root"
    );
}

/// Every colour a Files row draws over its fills (`side`, hovered, selected) reaches
/// `MARK_MIN` on each, in every built-in theme (Task 1 review: the tints and git marks on
/// the hovered and selected fills; M11al Task 10: those are now `side_hover` and
/// `side_selected`).
#[test]
fn type_tints_and_marks_read_on_every_files_row_fill() {
    use fuxx_ui::theme::tokens::contrast;
    let mut failures = vec![];
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        let fills = [
            ("side", ui.side),
            ("side_hover", ui.side_hover),
            ("side_selected", ui.side_selected),
        ];
        // (The icons chore, 2026-12-04: the type tints are gone; files show their logos.)
        let marks = [Mark::Modified, Mark::Added, Mark::Deleted]
            .map(|m| (format!("{m:?}"), mark_color(m, &theme)));
        for (what, ink) in &marks {
            for (fill_name, fill) in fills {
                let ratio = contrast(*ink, fill);
                if ratio < MARK_MIN {
                    failures.push(format!("{name}: {what} on {fill_name} is {ratio:.2}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn the_rows_inks_are_the_marks() {
    // (Part 4: the tree's icons are one quiet grey; the type tints are the palette's.)
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let inks = RowInks::of(&theme);
        for mark in [Mark::Modified, Mark::Added, Mark::Deleted] {
            assert_eq!(
                inks.mark(mark),
                mark_color(mark, &theme),
                "{name}: {mark:?}"
            );
        }
    }
}

/// Part 4: no chevron column; each level is 16 pt, and a guide runs down the middle of
/// that level's 16 pt icon (from the pill's left: its 12 pt padding, then the levels).
#[test]
fn guides_sit_at_each_ancestor_level_s_icon_centre() {
    assert!(guides(0).is_empty(), "none at the top level");
    // At the 12 pt icon's centre (the Git tab's size since 2026-11-22).
    // Down the middle of the Files tree's 14 pt icons (the fold motion chore: "slighly bigger").
    assert_eq!(guides(1), vec![19.0]);
    assert_eq!(guides(3), vec![19.0, 35.0, 51.0]);
}

/// Part 4 (Files A): only changed files carry colour, a file's name and its letter; a
/// deleted file's name is struck through; a folder holding changes only shows a dot.
#[test]
fn a_changed_file_is_coloured_and_a_folder_with_changes_gets_a_dot() {
    let file = |m| mark_look(false, m);
    let folder = |m| mark_look(true, m);
    assert_eq!(file(None), MarkLook::default(), "unchanged: plain");
    assert_eq!(folder(None), MarkLook::default());
    assert_eq!(
        file(Some(Mark::Modified)),
        MarkLook {
            tail: Some("M"),
            name_marked: true,
            struck: false
        }
    );
    assert_eq!(
        file(Some(Mark::Added)),
        MarkLook {
            tail: Some("A"),
            name_marked: true,
            struck: false
        }
    );
    assert_eq!(
        file(Some(Mark::Deleted)),
        MarkLook {
            tail: Some("D"),
            name_marked: true,
            struck: true
        }
    );
    for m in [Mark::Modified, Mark::Added, Mark::Deleted] {
        assert_eq!(
            folder(Some(m)),
            MarkLook {
                tail: Some("\u{2022}"),
                name_marked: false,
                struck: false
            },
            "{m:?}: a dot, the name plain"
        );
    }
}

#[test]
fn the_panels_share_one_set_of_sizes() {
    // M11al §6.5: roomier rows, pills inset 10 with 12 inside, names 13.5.
    assert_eq!((PILL_INSET, PILL_PAD, PILL_RADIUS), (10.0, 12.0, 9.0));
    // (The Git tab's rows are smaller since 2026-11-20: `changes_panel::GIT_*`.)
    assert_eq!(NAME, crate::changes_panel::GIT_NAME);
    // The designer's redesign (your words: "yes build it"): one quiet field 30 tall, 8 in
    // from the sides, corners 8.
    assert_eq!((FILTER, FILTER_RADIUS, FILTER_SIDE), (30.0, 8.0, 8.0));
    // A plain 36 pt header row (no repo card), Changes' 8 more for its bar; the folder's
    // name a button padded 6, so its words land on the 12 pt edge.
    assert_eq!(HEADER, 36.0);
    assert_eq!(crate::changes_panel::HEADER, 44.0);
    assert_eq!(TITLE_PAD, 6.0);
    // The Git tab's sizes (2026-11-22).
    assert_eq!((TEXT, SMALL, TITLE), (12.0, 11.0, 14.0));
    assert_eq!(ICON, 12.0);
    // The Files tree slightly bigger (the fold motion chore, your words: "make the file tree on the right bar
    // slighly bigger"): its own rows, names and icons; Changes and Activity keep the sizes above.
    assert_eq!((FILE_ROW, FILE_NAME, FILE_ICON), (26.0, 13.0, 14.0));
    // A row's content starts 22 in (10 + 12); the headers keep the 12 pt edge.
    assert_eq!(PILL_INSET + PILL_PAD, 22.0);
    assert_eq!(EDGE, 12.0);
    assert_eq!((HEADER_BUTTON, HEADER_ICON), (26.0, 15.0));
    assert_eq!(INDENT, 16.0);
}
