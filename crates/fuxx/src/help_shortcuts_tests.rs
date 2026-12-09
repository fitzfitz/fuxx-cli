use super::*;

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, k)| (a.to_string(), k.to_string()))
        .collect()
}

#[test]
fn key_labels_follow_mac_order_and_symbols() {
    for (keystroke, label) in [
        ("cmd-shift-d", "\u{21e7}\u{2318}D"),
        ("ctrl-cmd-=", "\u{2303}\u{2318}="),
        ("cmd-alt-left", "\u{2325}\u{2318}\u{2190}"),
        ("cmd-}", "\u{21e7}\u{2318}]"),
        ("cmd-{", "\u{21e7}\u{2318}["),
        ("shift-pageup", "\u{21e7}\u{21de}"),
        ("ctrl-shift-tab", "\u{2303}\u{21e7}\u{21e5}"),
        ("cmd-\\", "\u{2318}\\"),
        ("cmd-/", "\u{2318}/"),
        ("cmd--", "\u{2318}-"),
    ] {
        assert_eq!(key_label(keystroke), label, "{keystroke}");
    }
}

#[test]
fn the_nine_workspace_keys_are_one_row() {
    let list: Vec<(String, String)> = (1..=9)
        .map(|n| (format!("workspace::SelectSession{n}"), format!("cmd-{n}")))
        .collect();
    let rows = shortcut_rows(&list);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Go to workspace 1\u{2013}9");
    assert_eq!(rows[0].keys, "\u{2318}1 \u{2013} \u{2318}9");
}

#[test]
fn two_keys_for_one_action_are_joined_with_a_slash() {
    let rows = shortcut_rows(&pairs(&[
        ("view::Bigger", "cmd-="),
        ("view::Bigger", "cmd-+"),
    ]));
    assert_eq!(rows[0].keys, "\u{2318}= / \u{2318}+");
}

#[test]
fn a_terminal_binding_is_in_the_terminal_group() {
    let rows = shortcut_rows(&pairs(&[("terminal::Copy", "cmd-c")]));
    assert_eq!(rows[0].group, ShortcutGroup::Terminal);
    assert_eq!(rows[0].name, "Copy");
}

#[test]
fn the_right_sidebar_is_under_window_and_app_with_its_keys() {
    let rows = shortcut_rows(&pairs(&[("workspace::ToggleRightSidebar", "alt-cmd-\\")]));
    assert_eq!(rows[0].group, ShortcutGroup::WindowAndApp);
    assert_eq!(rows[0].name, "Toggle Right Sidebar");
    assert_eq!(rows[0].keys, "\u{2325}\u{2318}\\");
}

#[test]
fn a_file_tab_s_find_keys_are_under_tabs() {
    let rows = shortcut_rows(&pairs(&[
        ("file_tab::Find", "cmd-f"),
        ("file_tab::FindNext", "cmd-g"),
        ("file_tab::FindPrev", "cmd-shift-g"),
        ("file_tab::CloseFind", "escape"),
    ]));
    let got: Vec<(ShortcutGroup, &str, &str)> = rows
        .iter()
        .map(|r| (r.group, r.name, r.keys.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (ShortcutGroup::Tabs, "Find in File\u{2026}", "\u{2318}F"),
            (ShortcutGroup::Tabs, "Find Next", "\u{2318}G"),
            (ShortcutGroup::Tabs, "Find Previous", "\u{21e7}\u{2318}G"),
        ]
    );
}

#[test]
fn unlisted_actions_are_left_out_and_repeats_are_merged() {
    let rows = shortcut_rows(&pairs(&[
        ("name_input::Confirm", "enter"),
        ("workspace::NextTab", "ctrl-tab"),
        ("workspace::NextTab", "ctrl-tab"),
    ]));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].keys, "\u{2303}\u{21e5}");
}

#[test]
fn rows_are_found_by_name_or_keys() {
    let rows = shortcut_rows(&pairs(&[
        ("workspace::SplitRight", "cmd-d"),
        ("workspace::NewTab", "cmd-t"),
    ]));
    let split = rows.iter().find(|r| r.name == "Split Right").unwrap();
    assert!(row_matches(split, "split"));
    assert!(row_matches(split, "\u{2318}d"));
    assert!(row_matches(split, "cmd d"));
    assert!(row_matches(split, "cmd-d"));
    assert!(row_matches(split, ""));
    assert!(!row_matches(split, "zzz"));
}

#[test]
fn rows_are_found_by_group() {
    let rows = shortcut_rows(&pairs(&[
        ("terminal::Copy", "cmd-c"),
        ("browser_tab::Reload", "cmd-r"),
    ]));
    let copy = rows.iter().find(|r| r.name == "Copy").unwrap();
    let reload = rows.iter().find(|r| r.name == "Reload").unwrap();
    assert!(row_matches(copy, "Terminal"));
    assert!(!row_matches(reload, "terminal"));
    assert!(row_matches(reload, "browser pages"));
    assert_eq!(ShortcutGroup::WindowAndApp.label(), "Window & app");
}

/// The Help panel's real list (was the `help` scene's window-free checks, M11aj Task 10):
/// "split" finds Split Right and Split Down, "palette" finds Command Palette… alone.
#[test]
fn split_and_palette_find_their_rows_in_the_real_list() {
    let rows = crate::help_panel::shortcut_list(false);
    let found = |query: &str| -> Vec<&str> {
        rows.iter()
            .filter(|r| row_matches(r, query))
            .map(|r| r.name)
            .collect()
    };
    let split = found("split");
    assert_eq!(split.len(), 2, "\"split\": {split:?}");
    assert!(split.contains(&"Split Right") && split.contains(&"Split Down"));
    assert_eq!(found("palette"), ["Command Palette\u{2026}"]);
}

#[test]
fn block_keys_are_in_the_terminal_group() {
    let rows = shortcut_rows(&binding_pairs(&crate::key_bindings()));
    let terminal: Vec<(&str, &str)> = rows
        .iter()
        .filter(|r| r.group == ShortcutGroup::Terminal)
        .map(|r| (r.name, r.keys.as_str()))
        .collect();
    for row in [
        ("Previous command", "\u{21e7}\u{2318}\u{2191}"),
        ("Next command", "\u{21e7}\u{2318}\u{2193}"),
        ("Copy command output", "\u{21e7}\u{2318}C"),
    ] {
        assert!(terminal.contains(&row), "{row:?} in {terminal:?}");
    }
    // ⌘↑ / ⌘↓ still scroll a page.
    assert!(terminal.contains(&("Scroll up a page", "\u{21e7}\u{21de} / \u{2318}\u{2191}")));
    assert!(terminal.contains(&("Scroll down a page", "\u{21e7}\u{21df} / \u{2318}\u{2193}")));
}

/// Prompt suggestions and history (chores after M11ar) are listed with the agent tab's keys.
#[test]
fn suggestion_and_prompt_history_keys_are_listed() {
    let rows = shortcut_rows(&binding_pairs(&crate::key_bindings()));
    let tabs: Vec<(&str, &str)> = rows
        .iter()
        .filter(|r| r.group == ShortcutGroup::Tabs)
        .map(|r| (r.name, r.keys.as_str()))
        .collect();
    for row in [
        ("Take Agent Suggestion", "\u{21e5}"),
        ("Previous Prompt", "\u{2191} / \u{2303}P"),
        ("Next Prompt", "\u{2193} / \u{2303}N"),
    ] {
        assert!(tabs.contains(&row), "{row:?} in {tabs:?}");
    }
}

#[test]
fn every_binding_is_listed_or_marked_unlisted() {
    let mut bindings = crate::key_bindings();
    bindings.extend(crate::persistent_bindings());
    bindings.extend(crate::new_bindings());
    for (action, keystroke) in binding_pairs(&bindings) {
        assert_ne!(
            describe(&action),
            Describe::Unknown,
            "{action} ({keystroke})"
        );
    }
}

#[test]
fn keys_for_matches_the_help_rows() {
    let mut bindings = crate::new_bindings().to_vec();
    bindings.extend(crate::key_bindings());
    let pairs = binding_pairs(&bindings);
    assert_eq!(
        keys_for(&pairs, "view::Bigger").as_deref(),
        Some("\u{2318}= / \u{2318}+")
    );
    assert_eq!(keys_for(&pairs, "workspace::MoveSessionUp"), None);
    let mut checked = 0;
    for row in crate::help_panel::shortcut_list(false) {
        let mut actions: Vec<&str> = pairs
            .iter()
            .filter(|(a, _)| describe(a) == Describe::Listed(row.group, row.name))
            .map(|(a, _)| a.as_str())
            .collect();
        actions.dedup();
        if let [action] = actions.as_slice() {
            assert_eq!(keys_for(&pairs, action).as_deref(), Some(row.keys.as_str()));
            checked += 1;
        }
    }
    assert!(checked > 30, "only {checked} rows checked");
}

#[test]
fn groups_come_in_order() {
    let rows = shortcut_rows(&binding_pairs(&crate::key_bindings()));
    assert!(rows.windows(2).all(|w| w[0].group <= w[1].group));
    for group in [
        ShortcutGroup::Workspaces,
        ShortcutGroup::Tabs,
        ShortcutGroup::Panes,
        ShortcutGroup::Terminal,
        ShortcutGroup::BrowserPages,
        ShortcutGroup::WindowAndApp,
    ] {
        assert!(rows.iter().any(|r| r.group == group), "{group:?} is empty");
    }
}

#[test]
fn command_k_and_p_are_listed() {
    let rows = crate::help_panel::shortcut_list(false);
    let row = |group, name: &str, keys: &str| {
        rows.iter()
            .any(|r| r.group == group && r.name == name && r.keys == keys)
    };
    assert!(row(
        ShortcutGroup::WindowAndApp,
        "Command Palette\u{2026}",
        "\u{2318}K"
    ));
    assert!(row(
        ShortcutGroup::Workspaces,
        "Go to Workspace\u{2026}",
        "\u{2318}P"
    ));
    assert!(!rows.iter().any(|r| r.name.starts_with("Go to Session")));
    assert_eq!(describe("palette::NextScope"), Describe::Unlisted);
    assert_eq!(describe("new_tab_menu::IconNext"), Describe::Unlisted);
    assert_eq!(describe("switcher::SelectNext"), Describe::Unknown);
}
