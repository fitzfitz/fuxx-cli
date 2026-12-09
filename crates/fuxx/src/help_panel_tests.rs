use super::{HelpPage, HelpStep, help_step, shortcut_list};
use crate::help_shortcuts::ShortcutGroup;

/// (name, keys) of each row in `group`, in order, with persistent sessions off.
fn rows_of(group: ShortcutGroup) -> Vec<(&'static str, String)> {
    rows_of_with(group, false)
}

fn rows_of_with(group: ShortcutGroup, persistent: bool) -> Vec<(&'static str, String)> {
    shortcut_list(persistent)
        .into_iter()
        .filter(|r| r.group == group)
        .map(|r| (r.name, r.keys))
        .collect()
}

#[test]
fn the_list_starts_with_new_workspace_and_new_tab() {
    let workspaces = rows_of(ShortcutGroup::Workspaces);
    assert_eq!(workspaces[0], ("New Workspace", "\u{2318}N".to_string()));
    let tabs = rows_of(ShortcutGroup::Tabs);
    assert_eq!(tabs[0], ("New Tab", "\u{2318}T".to_string()));
}

#[test]
fn command_slash_is_listed_under_window_and_app() {
    assert!(
        rows_of(ShortcutGroup::WindowAndApp)
            .contains(&("Keyboard Shortcuts", "\u{2318}/".to_string()))
    );
}

#[test]
fn quit_and_end_all_sessions_is_listed_only_while_it_is_bound() {
    let row = (
        "Quit fuxx and End All Sessions",
        "\u{2325}\u{2318}Q".to_string(),
    );
    assert!(rows_of_with(ShortcutGroup::WindowAndApp, true).contains(&row));
    assert!(!rows_of_with(ShortcutGroup::WindowAndApp, false).contains(&row));
}

#[test]
fn asking_again_closes_only_from_the_key_main_window() {
    use HelpPage::{Commands, Shortcuts};
    // The main window was key: the shown page toggles closed, another one replaces it.
    assert_eq!(help_step(None, Shortcuts, true), HelpStep::Open);
    assert_eq!(help_step(Some(Shortcuts), Shortcuts, true), HelpStep::Close);
    assert_eq!(help_step(Some(Commands), Shortcuts, true), HelpStep::Open);
    assert_eq!(help_step(Some(Commands), Commands, true), HelpStep::Close);
    // From Preferences or a popped-out page: shown, never closed.
    assert_eq!(help_step(None, Shortcuts, false), HelpStep::Open);
    assert_eq!(help_step(Some(Shortcuts), Shortcuts, false), HelpStep::Keep);
    assert_eq!(help_step(Some(Commands), Shortcuts, false), HelpStep::Open);
    assert_eq!(help_step(Some(Commands), Commands, false), HelpStep::Keep);
}
