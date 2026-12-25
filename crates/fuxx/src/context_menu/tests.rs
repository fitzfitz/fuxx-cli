//! The shared menu's tests.

use super::*;

/// The icons chore (2026-12-04): each row's icon; Open has none (its name says it).
#[test]
fn every_action_says_its_icon() {
    use MenuAction as A;
    use fuxx_ui::icons::Icon::*;
    let u = || "u".to_string();
    let cases = [
        (A::OpenLink(u()), Some(Link)),
        (A::OpenInBrowser(u()), Some(OpenExternal)),
        (A::CopyLink(u()), Some(Copy)),
        (A::Cut, Some(Scissors)),
        (A::Copy, Some(Copy)),
        (A::Paste, Some(Paste)),
        (A::SelectAll, Some(SelectAll)),
        (A::AddToChat, Some(AddToChat)),
        (A::Open, None),
        (A::OpenToSide, Some(SideBySide)),
        (A::ShowChanges, Some(GitCompare)),
        (A::Reveal, Some(FolderOpen)),
        (A::CopyPath, Some(Copy)),
        (A::CopyRelativePath, Some(Copy)),
        (A::Rename, Some(Pencil)),
        (A::NewFile, Some(FilePlus)),
        (A::NewFolder, Some(FolderPlus)),
        (A::OpenInTerminal, Some(Terminal)),
        (A::Trash, Some(Trash)),
        (A::ResumeSession, Some(RotateCcw)),
        (A::DeleteSession, Some(Trash)),
        (A::GoToSession, Some(ArrowUpRight)),
        (A::ClassicSession, Some(Terminal)),
        (A::SelectSession, Some(Check)),
        (A::ClearSessions, None),
        (A::DeletePicked, Some(Trash)),
    ];
    for (action, icon) in cases {
        assert_eq!(action.icon(), icon, "{action:?}");
    }
}

fn labels(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .map(|e| match e {
            Entry::Item(i) => i.label.clone(),
            Entry::Separator => "-".into(),
        })
        .collect()
}

fn found<'a>(entries: &'a [Entry], label: &str) -> &'a MenuItem {
    entries
        .iter()
        .find_map(|e| match e {
            Entry::Item(i) if i.label == label => Some(i),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {label}"))
}

#[test]
fn add_to_chat_names_its_agent() {
    assert_eq!(add_label("Claude"), "Add to Claude Chat");
}

#[test]
fn text_with_a_link_and_a_selection_has_both_groups() {
    let m = text_menu(true, Some("https://a.dev"), Some("Claude"));
    assert_eq!(
        labels(&m),
        [
            "Open Link",
            "Open in Default Browser",
            "Copy Link",
            "-",
            "Copy",
            "Add to Claude Chat"
        ]
    );
    assert_eq!(
        found(&m, "Copy Link").action,
        MenuAction::CopyLink("https://a.dev".into())
    );
    assert_eq!(found(&m, "Copy").keys, Some("\u{2318}C"));
}

#[test]
fn copy_shows_disabled_but_add_to_chat_and_links_go_when_they_dont_apply() {
    let m = text_menu(false, None, Some("Claude"));
    assert_eq!(labels(&m), ["Copy"]);
    assert!(!found(&m, "Copy").enabled);
    // A selection with nowhere to add it (an SSH workspace): no Add to Chat.
    let m = text_menu(true, None, None);
    assert_eq!(labels(&m), ["Copy"]);
    assert!(found(&m, "Copy").enabled);
}

#[test]
fn the_chat_menu_adds_select_all_with_nothing_selected() {
    // Nothing selected, no link: Copy (disabled) and Select All.
    let m = chat_menu(false, None, "Claude");
    assert_eq!(labels(&m), ["Copy", "-", "Select All"]);
    assert!(!found(&m, "Copy").enabled);
    assert_eq!(found(&m, "Select All").keys, Some("\u{2318}A"));
    assert_eq!(found(&m, "Select All").action, MenuAction::SelectAll);
    // A selection: Copy and Add to Chat (its own tab), no Select All.
    let m = chat_menu(true, None, "Claude");
    assert_eq!(labels(&m), ["Copy", "Add to Claude Chat"]);
    // On a link with nothing selected: the link's group first.
    let m = chat_menu(false, Some("https://a.dev"), "Agy");
    assert_eq!(
        labels(&m),
        [
            "Open Link",
            "Open in Default Browser",
            "Copy Link",
            "-",
            "Copy",
            "-",
            "Select All"
        ]
    );
}

#[test]
fn the_box_menu_is_cut_copy_paste_and_select_all() {
    let m = editable_menu(false);
    assert_eq!(labels(&m), ["Cut", "Copy", "Paste", "-", "Select All"]);
    assert!(!found(&m, "Cut").enabled && !found(&m, "Copy").enabled);
    assert!(found(&m, "Paste").enabled && found(&m, "Select All").enabled);
    assert_eq!(found(&m, "Cut").keys, Some("\u{2318}X"));
    assert_eq!(found(&m, "Cut").action, MenuAction::Cut);
    assert_eq!(found(&m, "Select All").keys, Some("\u{2318}A"));
    let m = editable_menu(true);
    assert!(found(&m, "Cut").enabled && found(&m, "Copy").enabled);
}

#[test]
fn the_terminal_menu_is_copy_paste_and_select_all() {
    let m = terminal_menu(false, None, Some("Claude"));
    assert_eq!(labels(&m), ["Copy", "Paste", "-", "Select All"]);
    assert!(!found(&m, "Copy").enabled);
    assert!(found(&m, "Paste").enabled && found(&m, "Select All").enabled);
    assert_eq!(found(&m, "Paste").keys, Some("\u{2318}V"));
    let m = terminal_menu(true, Some("mailto:a@b.c"), Some("Agy"));
    assert_eq!(
        labels(&m),
        [
            "Open Link",
            "Open in Default Browser",
            "Copy Link",
            "-",
            "Copy",
            "Add to Agy Chat",
            "Paste",
            "-",
            "Select All"
        ]
    );
}

#[test]
fn a_files_file_row_menu() {
    let m = file_tree_menu(false, None, true);
    assert_eq!(
        labels(&m),
        [
            "Open",
            "Open to the Side",
            "Show Changes",
            "-",
            "Reveal in Finder",
            "Copy Path",
            "Copy Relative Path",
            "-",
            "Rename\u{2026}",
            "-",
            "Move to Trash"
        ]
    );
    assert!(found(&m, "Move to Trash").danger);
    assert_eq!(found(&m, "Move to Trash").keys, Some("\u{2318}\u{232b}"));
    assert_eq!(found(&m, "Copy Path").keys, Some("\u{2325}\u{2318}C"));
    assert_eq!(
        found(&m, "Copy Relative Path").keys,
        Some("\u{2325}\u{21e7}\u{2318}C")
    );
    assert_eq!(found(&m, "Open").keys, Some("\u{21a9}"));
    // Unmarked: no Show Changes. With a target (wave 3's pills): Add to Chat after Open to
    // the Side.
    let m = file_tree_menu(false, Some("Claude"), false);
    assert_eq!(
        labels(&m)[..4],
        ["Open", "Open to the Side", "Add to Claude Chat", "-"]
    );
}

#[test]
fn a_files_folder_row_menu() {
    let m = file_tree_menu(true, None, true);
    assert_eq!(
        labels(&m),
        [
            "New File\u{2026}",
            "New Folder\u{2026}",
            "-",
            "Open in Terminal",
            "Reveal in Finder",
            "Copy Path",
            "Copy Relative Path",
            "-",
            "Rename\u{2026}",
            "-",
            "Move to Trash"
        ]
    );
    let m = file_tree_menu(true, Some("Claude"), false);
    assert_eq!(
        found(&m, "Add to Claude Chat").action,
        MenuAction::AddToChat
    );
}

#[test]
fn arrows_skip_separators_and_disabled_items_and_stop_at_the_ends() {
    // Copy (disabled), Paste, -, Select All.
    let m = terminal_menu(false, None, None);
    assert_eq!(step(&m, None, true), Some(1));
    assert_eq!(step(&m, Some(1), true), Some(3));
    assert_eq!(step(&m, Some(3), true), Some(3));
    assert_eq!(step(&m, Some(3), false), Some(1));
    // Copy is disabled: ↑ from Paste stays.
    assert_eq!(step(&m, Some(1), false), Some(1));
    assert_eq!(step(&m, None, false), Some(3));
    assert_eq!(step(&[], None, true), None);
}

#[test]
fn its_height_counts_items_separators_padding_and_edge() {
    let m = terminal_menu(false, None, None);
    assert_eq!(height(&m), 3.0 * ITEM + SEPARATOR + 2.0 * PAD + 2.0);
}

#[test]
fn it_opens_at_the_pointer_and_flips_where_it_wont_fit() {
    let window = Rect {
        x: 0.0,
        y: 0.0,
        w: 1000.0,
        h: 800.0,
    };
    // Room below and right: at the pointer.
    assert_eq!(place((100.0, 100.0), 220.0, 200.0, window), (100.0, 100.0));
    // Near the bottom right: flipped up and left, its corner at the pointer.
    assert_eq!(place((900.0, 700.0), 220.0, 200.0, window), (680.0, 500.0));
    // No room either way down (taller than both halves): held 8 from the top.
    assert_eq!(place((100.0, 300.0), 220.0, 790.0, window).1, 8.0);
    // Flipped left wouldn't fit either: held 8 from the right edge.
    let narrow = Rect { w: 300.0, ..window };
    assert_eq!(place((150.0, 100.0), 220.0, 100.0, narrow).0, 72.0);
}

/// A session's right-click in the sidebar's Agents panel (chore 2026-12-19).
fn item_at(menu: &[Entry], at: usize) -> &MenuItem {
    let Entry::Item(i) = &menu[at] else {
        panic!("an item at {at}")
    };
    i
}

#[test]
fn session_menu_closed() {
    let menu = session_menu(SessionCase::Closed { picked: false });
    assert_eq!(
        labels(&menu),
        [
            "Resume",
            "Open in Classic View",
            "Select",
            "-",
            "Delete\u{2026}"
        ]
    );
    for at in [0, 1, 2, 4] {
        assert!(item_at(&menu, at).enabled, "{at}");
    }
    let delete = item_at(&menu, 4);
    assert!(delete.danger);
    assert_eq!(delete.action, MenuAction::DeleteSession);
    assert_eq!(item_at(&menu, 0).action, MenuAction::ResumeSession);
    assert_eq!(item_at(&menu, 1).action, MenuAction::ClassicSession);
    assert_eq!(item_at(&menu, 2).action, MenuAction::SelectSession);
    let picked = session_menu(SessionCase::Closed { picked: true });
    assert_eq!(item_at(&picked, 2).label, "Deselect");
}

#[test]
fn session_menu_open() {
    let menu = session_menu(SessionCase::Open);
    assert_eq!(
        labels(&menu),
        ["Go to Tab", "Open in Classic View", "-", "Delete\u{2026}"]
    );
    assert_eq!(item_at(&menu, 0).action, MenuAction::GoToSession);
    assert!(item_at(&menu, 0).enabled && item_at(&menu, 1).enabled);
    assert!(!item_at(&menu, 3).enabled);
}

#[test]
fn session_menu_picked() {
    let menu = session_menu(SessionCase::Picked(2));
    assert_eq!(
        labels(&menu),
        ["Delete 2 Sessions\u{2026}", "Clear Selection"]
    );
    let delete = item_at(&menu, 0);
    assert!(delete.danger && delete.enabled);
    assert_eq!(delete.action, MenuAction::DeletePicked);
    assert_eq!(item_at(&menu, 1).action, MenuAction::ClearSessions);
}
