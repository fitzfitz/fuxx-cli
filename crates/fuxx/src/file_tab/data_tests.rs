//! Tests for a file tab's data and the layout's file rules.

use super::*;
use crate::layout_test_kit::{file, *};
use fuxx_terminal_ui::layout::{self as terminal_layout, TerminalLayout};
use fuxx_workspace::model::split_tree::*;
use fuxx_workspace::model::*;
use fuxx_workspace::tab::{SavedTab, TabData};

#[test]
fn a_file_tab_round_trips_through_the_saved_shape() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(11)).unwrap();
    let f = m.add_tab(a.pane, file("/w/api/src/main.rs")).unwrap();
    m.split(a.pane, Axis::Row, file("/w/api/Cargo.toml"))
        .unwrap();
    m.select_tab(f.tab);
    let session = |id: u64| Some((id - 11) as usize);
    let (saved, active) = terminal_layout::to_saved(&m, session);
    assert_eq!(
        nth_leaf(&saved[0].layout, 0).unwrap().tabs,
        [
            fuxx_terminal_ui::layout::saved_terminal(0),
            FileData {
                path: PathBuf::from("/w/api/src/main.rs"),
                mode: FileMode::Plain,
                preview: false,
                side_by_side: false
            }
            .saved(),
        ]
    );
    let json = serde_json::to_string(&saved).unwrap();
    assert!(
        json.contains(r#""kind":"file","path":"/w/api/src/main.rs","mode":"plain""#),
        "{json}"
    );
    let back: Vec<SavedWorkspace> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, saved);
    let m2 = crate::terminal_host::from_saved(&back, active, &[Some(11)]);
    ok(&m2);
    assert_eq!(shape(&m2), shape(&m));
    assert_eq!(
        &m2.focused_tab().and_then(|t| m2.tab(t)).unwrap().data,
        &file("/w/api/src/main.rs"),
        "the file tab keeps the focus"
    );
    assert_eq!(terminal_layout::to_saved(&m2, session), (saved, active));
}

/// A saved file tab's data, as its kind reads it.
fn loaded_file(tab: &SavedTab) -> FileData {
    let data = load(&tab.data).expect("it reads");
    file_of(data.as_ref()).expect("a file tab's data").clone()
}

#[test]
fn a_saved_file_tab_without_a_mode_loads_as_plain() {
    let tab: SavedTab = serde_json::from_str(r#"{"kind":"file","path":"/x"}"#).unwrap();
    assert_eq!(
        loaded_file(&tab),
        FileData::new("/x".into(), FileMode::Plain)
    );
    let diff: SavedTab =
        serde_json::from_str(r#"{"kind":"file","path":"/x","mode":"diff"}"#).unwrap();
    assert_eq!(
        loaded_file(&diff),
        FileData::new("/x".into(), FileMode::Diff)
    );
    assert_eq!(FileMode::default(), FileMode::Plain);
}

/// M11ac: a file tab's Markdown Preview is saved with it; a file from before has it off,
/// and a tab with it off is written as before (no `preview` key).
#[test]
fn a_saved_file_tab_keeps_its_preview_and_an_old_one_has_it_off() {
    let old: SavedTab = serde_json::from_str(r#"{"kind":"file","path":"/x.md"}"#).unwrap();
    assert_eq!(
        loaded_file(&old),
        FileData::new("/x.md".into(), FileMode::Plain)
    );
    let off = serde_json::to_string(&old).unwrap();
    assert!(!off.contains("preview"), "{off}");
    let on = FileData {
        path: PathBuf::from("/x.md"),
        mode: FileMode::Plain,
        preview: true,
        side_by_side: false,
    }
    .saved();
    let json = serde_json::to_string(&on).unwrap();
    assert!(json.contains(r#""preview":true"#), "{json}");
    assert_eq!(serde_json::from_str::<SavedTab>(&json).unwrap(), on);
}

#[test]
fn a_file_tab_s_preview_round_trips_and_follows_a_move() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(11)).unwrap();
    let f = m.add_tab(a.pane, file("/w/README.md")).unwrap();
    let g = m.add_tab(a.pane, file("/w/notes.md")).unwrap();
    assert!(!m.md_preview(f.tab));
    assert!(m.set_md_preview(f.tab, true));
    assert!(!m.set_md_preview(f.tab, true), "already on");
    assert!(!m.set_md_preview(TabId(999), true), "unknown");
    assert!(!m.set_md_preview(a.tab, true), "not a file tab");
    // Moved to its own pane: still on.
    m.split(a.pane, Axis::Row, file("/w/other.md")).unwrap();
    let right = m.focused_pane().unwrap();
    m.move_tab(f.tab, right, 0).unwrap();
    assert!(m.md_preview(f.tab));
    let session = |id: u64| Some((id - 11) as usize);
    let (saved, active) = terminal_layout::to_saved(&m, session);
    let back = crate::terminal_host::from_saved(&saved, active, &[Some(11)]);
    let previews: Vec<PathBuf> = back
        .tabs()
        .filter(|t| back.md_preview(t.id))
        .filter_map(|t| crate::file_tab::data::file_of(t.data.as_ref()).map(|f| f.path.clone()))
        .collect();
    assert_eq!(previews, [PathBuf::from("/w/README.md")]);
    assert_eq!(terminal_layout::to_saved(&back, session), (saved, active));
    // Off again, and closed: forgotten.
    assert!(m.set_md_preview(f.tab, false));
    assert!(!m.md_preview(f.tab));
    m.set_md_preview(g.tab, true);
    m.close_tab(g.tab);
    assert!(!m.md_preview(g.tab));
}

/// M11ah: a file tab's side by side is saved with it; a file from before has it off, a tab
/// with it off is written as before (no `side_by_side` key), and a closed tab forgets it.
#[test]
fn side_by_side_is_saved_per_file_tab_and_off_by_default() {
    let old: SavedTab =
        serde_json::from_str(r#"{"kind":"file","path":"/x.rs","mode":"diff"}"#).unwrap();
    assert_eq!(
        loaded_file(&old),
        FileData::new("/x.rs".into(), FileMode::Diff)
    );
    let off = serde_json::to_string(&old).unwrap();
    assert!(!off.contains("side_by_side"), "{off}");
    let mut m = Model::new();
    let a = m.new_workspace(0, term(11)).unwrap();
    let f = m.add_tab(a.pane, file("/w/src/main.rs")).unwrap();
    let g = m.add_tab(a.pane, file("/w/src/lib.rs")).unwrap();
    assert!(!m.side_by_side(f.tab), "off by default");
    assert!(m.set_side_by_side(f.tab, true));
    assert!(!m.set_side_by_side(f.tab, true), "already on");
    assert!(!m.set_side_by_side(TabId(999), true), "unknown");
    assert!(!m.set_side_by_side(a.tab, true), "not a file tab");
    assert!(m.side_by_side(f.tab));
    assert!(!m.side_by_side(g.tab), "per tab");
    let session = |id: u64| Some((id - 11) as usize);
    let (saved, active) = terminal_layout::to_saved(&m, session);
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains(r#""side_by_side":true"#), "{json}");
    assert_eq!(
        json.matches("side_by_side").count(),
        1,
        "only its tab: {json}"
    );
    let back: Vec<SavedWorkspace> = serde_json::from_str(&json).unwrap();
    let m2 = crate::terminal_host::from_saved(&back, active, &[Some(11)]);
    let on: Vec<PathBuf> = m2
        .tabs()
        .filter(|t| m2.side_by_side(t.id))
        .filter_map(|t| crate::file_tab::data::file_of(t.data.as_ref()).map(|f| f.path.clone()))
        .collect();
    assert_eq!(on, [PathBuf::from("/w/src/main.rs")]);
    assert_eq!(terminal_layout::to_saved(&m2, session), (saved, active));
    assert!(m.set_side_by_side(f.tab, false));
    assert!(!m.side_by_side(f.tab));
    m.set_side_by_side(g.tab, true);
    m.close_tab(g.tab);
    assert!(!m.side_by_side(g.tab), "closed: forgotten");
}

/// A single click's preview tab (M11t) showing another file shows it as source.
#[test]
fn a_preview_tab_showing_another_file_turns_preview_off() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let first = m
        .preview_file(a.pane, PathBuf::from("/w/a.md"), FileMode::Plain)
        .unwrap();
    m.set_md_preview(first.tab, true);
    let again = m
        .preview_file(a.pane, PathBuf::from("/w/a.md"), FileMode::Plain)
        .unwrap();
    assert!(m.md_preview(again.tab), "the same file keeps it");
    let next = m
        .preview_file(a.pane, PathBuf::from("/w/b.md"), FileMode::Plain)
        .unwrap();
    assert_eq!(next.tab, first.tab);
    assert!(!m.md_preview(next.tab));
}

#[test]
fn closing_a_file_tab_leaves_the_terminals_alone() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let f = m.add_tab(a.pane, file("/w/notes.md")).unwrap();
    m.add_tab(a.pane, term(2)).unwrap();
    let closed = m.close_tab(f.tab).unwrap();
    ok(&m);
    assert_eq!(closed.tabs.len(), 1);
    assert_eq!(&closed.tabs[0].data, &file("/w/notes.md"));
    assert!(closed.panes.is_empty() && closed.workspaces.is_empty());
    assert_eq!(tab_kinds(&m, a.pane), [term(1), term(2)]);
    assert_eq!(m.terminals(a.workspace), [1, 2]);
    // A file tab alone in a pane: its pane closes with it, the terminal's stays.
    let lone = m.split(a.pane, Axis::Row, file("/w/a.rs")).unwrap();
    let closed = m.close_tab(lone.tab).unwrap();
    ok(&m);
    assert_eq!(closed.panes, [lone.pane]);
    assert_eq!(shape(&m), [vec![vec![term(1), term(2)]]]);
    assert_eq!(m.focused_pane(), Some(a.pane));
}

#[test]
fn a_file_tab_holds_no_terminal() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.add_tab(a.pane, file("/w/a.rs")).unwrap();
    // The same file may be open in two panes (it isn't a terminal, which shows once).
    let b = m.split(a.pane, Axis::Row, file("/w/a.rs")).unwrap();
    ok(&m);
    assert_eq!(m.terminals(a.workspace), [1]);
    assert_eq!(m.tabs_of(a.workspace).len(), 3);
    // A workspace of a file only.
    let only = m.new_workspace(1, file("/w/b.rs")).unwrap();
    ok(&m);
    assert!(m.terminals(only.workspace).is_empty());
    let _ = b;
}

/// A single click previews a file (M11t, 2026-11-11, your call): the pane's one preview tab
/// shows it, replaced by the next preview; opening it (a double click) keeps it.
#[test]
fn a_preview_tab_is_reused_until_a_file_is_opened_for_good() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let p = |path: &str| PathBuf::from(path);
    let first = m
        .preview_file(a.pane, p("/w/a.rs"), FileMode::Plain)
        .unwrap();
    ok(&m);
    assert!(m.is_preview(first.tab));
    assert_eq!(m.focused_tab(), Some(first.tab));
    // Another preview: the same tab, now showing b.
    let second = m
        .preview_file(a.pane, p("/w/b.rs"), FileMode::Plain)
        .unwrap();
    assert_eq!(second.tab, first.tab);
    assert_eq!(tab_kinds(&m, a.pane), [term(1), file("/w/b.rs")]);
    // Opened for good (the double click): the same tab, no longer a preview.
    let kept = m.open_file(a.pane, p("/w/b.rs"), FileMode::Plain).unwrap();
    assert_eq!(kept.tab, first.tab);
    assert!(!m.is_preview(kept.tab));
    // The next preview is a new tab; a file already open is only selected.
    let third = m
        .preview_file(a.pane, p("/w/c.rs"), FileMode::Plain)
        .unwrap();
    assert_ne!(third.tab, kept.tab);
    assert!(m.is_preview(third.tab));
    let back = m
        .preview_file(a.pane, p("/w/b.rs"), FileMode::Plain)
        .unwrap();
    assert_eq!(back.tab, kept.tab);
    assert!(!m.is_preview(kept.tab), "still kept");
    assert_eq!(
        tab_kinds(&m, a.pane),
        [term(1), file("/w/b.rs"), file("/w/c.rs")]
    );
    // Pinned by hand; a closed preview is forgotten.
    assert!(m.pin(third.tab));
    assert!(!m.is_preview(third.tab));
    let fourth = m
        .preview_file(a.pane, p("/w/d.rs"), FileMode::Diff)
        .unwrap();
    m.close_tab(fourth.tab);
    assert!(!m.is_preview(fourth.tab));
    // Each pane has its own; a preview moved to another pane is kept for good there.
    let b = m.split(a.pane, Axis::Row, term(2)).unwrap();
    let here = m
        .preview_file(a.pane, p("/w/e.rs"), FileMode::Plain)
        .unwrap();
    let there = m
        .preview_file(b.pane, p("/w/f.rs"), FileMode::Plain)
        .unwrap();
    assert_ne!(here.tab, there.tab);
    assert!(m.is_preview(here.tab) && m.is_preview(there.tab));
    m.move_tab(here.tab, b.pane, 0);
    assert!(!m.is_preview(here.tab));
    ok(&m);
    // An unknown pane previews nothing.
    assert_eq!(
        m.preview_file(PaneId(999), p("/w/x"), FileMode::Plain),
        None
    );
}

#[test]
fn opening_a_file_twice_in_one_pane_gives_one_tab_selected() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let first = m
        .open_file(a.pane, PathBuf::from("/w/a.rs"), FileMode::Plain)
        .unwrap();
    assert_eq!(first.pane, a.pane);
    m.select_tab(a.tab);
    let again = m
        .open_file(a.pane, PathBuf::from("/w/a.rs"), FileMode::Plain)
        .unwrap();
    ok(&m);
    assert_eq!(again, first, "the tab it had");
    assert_eq!(tab_kinds(&m, a.pane), [term(1), file("/w/a.rs")]);
    assert_eq!(m.focused_tab(), Some(first.tab));
    // Another file is a new tab; the same file in another pane is that pane's own.
    let other = m
        .open_file(a.pane, PathBuf::from("/w/b.rs"), FileMode::Plain)
        .unwrap();
    assert_ne!(other.tab, first.tab);
    let b = m.split(a.pane, Axis::Row, term(2)).unwrap();
    let there = m
        .open_file(b.pane, PathBuf::from("/w/a.rs"), FileMode::Plain)
        .unwrap();
    ok(&m);
    assert_eq!(there.pane, b.pane);
    assert_ne!(there.tab, first.tab);
    assert_eq!(m.focused_tab(), Some(there.tab));
    // An unknown pane opens nothing.
    assert_eq!(
        m.open_file(PaneId(999), PathBuf::from("/w/a.rs"), FileMode::Plain),
        None
    );
}

fn diff_file(path: &str) -> Box<dyn TabData> {
    crate::file_tab::data::FileData::new(PathBuf::from(path), FileMode::Diff).boxed()
}

#[test]
fn opening_a_file_sets_its_mode_and_keeps_one_tab() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let plain = m
        .open_file(a.pane, PathBuf::from("/w/a.rs"), FileMode::Plain)
        .unwrap();
    // The same file in Diff: the same tab, now in Diff.
    let diff = m
        .open_file(a.pane, PathBuf::from("/w/a.rs"), FileMode::Diff)
        .unwrap();
    ok(&m);
    assert_eq!(diff, plain, "the tab it had");
    assert_eq!(tab_kinds(&m, a.pane), [term(1), diff_file("/w/a.rs")]);
    assert_eq!(m.focused_tab(), Some(plain.tab));
    // Plain again: the same tab, Plain.
    m.select_tab(a.tab);
    let back = m
        .open_file(a.pane, PathBuf::from("/w/a.rs"), FileMode::Plain)
        .unwrap();
    assert_eq!(back, plain);
    assert_eq!(tab_kinds(&m, a.pane), [term(1), file("/w/a.rs")]);
    assert_eq!(m.focused_tab(), Some(plain.tab));
    // Another pane gets its own tab, in its own mode.
    let b = m.split(a.pane, Axis::Row, term(2)).unwrap();
    let there = m
        .open_file(b.pane, PathBuf::from("/w/a.rs"), FileMode::Diff)
        .unwrap();
    ok(&m);
    assert_ne!(there.tab, plain.tab);
    assert_eq!(tab_kinds(&m, b.pane), [term(2), diff_file("/w/a.rs")]);
    assert_eq!(tab_kinds(&m, a.pane), [term(1), file("/w/a.rs")]);
}

#[test]
fn set_file_mode_is_false_for_a_terminal_or_the_same_mode() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let f = m.add_tab(a.pane, file("/w/a.rs")).unwrap();
    assert!(!m.set_file_mode(a.tab, FileMode::Diff), "a terminal");
    assert!(!m.set_file_mode(TabId(999), FileMode::Diff), "unknown");
    assert!(!m.set_file_mode(f.tab, FileMode::Plain), "the same mode");
    assert!(m.set_file_mode(f.tab, FileMode::Diff));
    assert_eq!(&m.tab(f.tab).unwrap().data, &diff_file("/w/a.rs"));
    assert!(!m.set_file_mode(f.tab, FileMode::Diff), "the same mode");
    assert!(m.set_file_mode(f.tab, FileMode::Plain));
    assert_eq!(&m.tab(f.tab).unwrap().data, &file("/w/a.rs"));
    ok(&m);
}

#[test]
fn a_diff_tab_round_trips_with_its_mode() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(11)).unwrap();
    let f = m
        .open_file(a.pane, PathBuf::from("/w/a.rs"), FileMode::Diff)
        .unwrap();
    let session = |id: u64| Some((id - 11) as usize);
    let (saved, active) = terminal_layout::to_saved(&m, session);
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains(r#""mode":"diff""#), "{json}");
    let back: Vec<SavedWorkspace> = serde_json::from_str(&json).unwrap();
    let m2 = crate::terminal_host::from_saved(&back, active, &[Some(11)]);
    ok(&m2);
    assert_eq!(
        &m2.tab(m2.focused_tab().unwrap()).unwrap().data,
        &diff_file("/w/a.rs")
    );
    let _ = f;
}
