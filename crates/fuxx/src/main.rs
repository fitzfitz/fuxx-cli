// fuxx — a native GPU terminal for running AI coding agents.
// Many sessions in one window, each with a live status ring and background notifications.

mod accounts;
mod activity;
mod activity_panel;
mod adopt;
mod agent_ask;
mod agent_box;
mod agent_catalog;
mod agent_chat;
mod agent_detect;
mod agent_ledger;
#[cfg(any(test, feature = "ui-shots"))]
mod agent_long_chat;
mod agent_phases;
mod agent_sessions;
mod agent_settings;
mod agent_status_line;
mod agent_step_words;
mod agent_steps;
mod agent_subagents;
mod agent_sweep;
mod agent_tab;
mod agent_tabs;
mod agent_tool_modal;
mod agent_top;
mod agent_turns;
mod agent_unfold;
mod agent_updates;
mod agent_view_cache;
mod api_client;
mod api_server;
mod app_log;
mod appearance;
mod branch_switcher;
mod browser_host;
mod changed_files;
mod changes_panel;
mod chrome_cache;
mod cli;
mod code_ask;
mod commit_line;
mod composer;
mod context_menu;
mod corner_tabs;
mod daemon_host;
mod edit_ledger_global;
mod edit_notes;
#[cfg(test)]
#[path = "feature_crates_tests.rs"]
mod feature_crates;
mod file_tab;
mod file_tree;
mod files_menu;
mod files_panel;
mod flying_fuxx;
mod folder_picker;
mod graph_panel;
mod help_commands;
mod help_menu;
mod help_panel;
mod help_shortcuts;
mod lane_follow;
#[cfg(test)]
mod layout_test_kit;
mod logos;
mod marks_state;
mod mcp;
mod md_preview;
mod mermaid_render;
mod mode_memory;
mod new_tab;
mod notification_list;
mod notifier;
mod palette;
mod palette_files;
mod palette_items;
mod pane_tab_menu;
mod panes;
mod plan_progress;
mod plugins;
mod preferences;
mod preferences_overlay;
mod preferences_plugins;
mod programs;
mod prompt_history;
mod rename_box;
mod restore;
mod right_sidebar;
mod right_sidebar_agents;
mod right_sidebar_agents_header;
mod scripting_state;
mod scroll_trace;
mod service_state;
mod session_list;
mod session_settings;
mod session_words;
mod settings_file;
mod shared_commands;
mod sidebar;
mod sidebar_toggle;
#[cfg(test)]
#[path = "source_scan_tests.rs"]
mod source_scan;
mod status_bar;
mod status_change;
mod storage;
mod switcher;
mod tab_bar;
mod tab_calls;
mod tab_facts;
mod tab_menu;
mod tab_tools;
mod temp_files;
mod terminal_host;
#[cfg(test)]
#[path = "test_temp_scan_tests.rs"]
mod test_temp_scan;
mod title_area;
#[cfg(feature = "ui-shots")]
mod ui_shots;
mod update_release;
mod update_settings;
mod updater;
mod usage_ping;
mod usage_strip;
mod usage_view;
mod welcome;
mod welcome_items;
mod window_settings;
mod workspace;
mod workspace_accounts;
mod workspace_agent;
mod workspace_api;
mod workspace_daemon;
mod workspace_flying;
mod workspace_git;
mod workspace_homes;
mod workspace_menu;
mod workspace_panels;
mod workspace_sessions;
mod workspace_tabs;
mod worktrees;
mod worktrees_panel;

use crate::agent_settings::PresetSettings;
use crate::scripting_state::ScriptingSettings;
use crate::session_settings::SessionSettings;
use fuxx_browser::open_shims;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

use futures::channel::mpsc::UnboundedReceiver;
use fuxx_term::{daemon, pty, shell_integration, stall_watch};
use gpui::{
    App, Bounds, Global, KeyBinding, Menu, MenuItem, OsAction, PromptLevel, QuitMode,
    TitlebarOptions, WindowBounds, WindowOptions, actions, point, prelude::*, px, size,
};
use gpui_platform::application;
use serde_json::{Value, json};

use api_client::ClientError;
use cli::Cli;
use fuxx_ui::components::name_input;
use fuxx_ui::platform::{app_icon, native_notify, reduce_motion};
use fuxx_ui::theme::tokens::size::TRAFFIC_LIGHTS;
use help_panel::HelpPage;
use preferences::FontStep;

use fuxx_workspace::actions::{Copy, ShowMenu};
use workspace::{
    AnswerWaitingQuestion, CloseSession, EqualizePanes, FocusPaneDown, FocusPaneLeft,
    FocusPaneRight, FocusPaneUp, LaunchPreset1, LaunchPreset2, LaunchPreset3, LaunchPreset4,
    LaunchPreset5, LaunchPreset6, LaunchPreset7, LaunchPreset8, LaunchPreset9, MoveSessionDown,
    MoveSessionUp, NewSessionInFolder, NewSshSession, NewTab, NewTabInWorkspaceFolder,
    NewWorkspace, NextNeedingYou, NextPane, NextSession, NextTab, OpenBrowser, OpenPalette,
    OpenSwitcher, PrevPane, PrevSession, PrevTab, RenameSession, SelectSession1, SelectSession2,
    SelectSession3, SelectSession4, SelectSession5, SelectSession6, SelectSession7, SelectSession8,
    SelectSession9, SplitDown, SplitRight, ToggleRightSidebar, ToggleSidebar, Workspace,
};

actions!(
    fuxx,
    [
        Quit,
        OpenPreferences,
        QuitAndEndSessions,
        Hide,
        CheckForUpdates
    ]
);

// The Help menu (M11d): ⌘/ opens Keyboard Shortcuts; the other items have no key.
actions!(
    help,
    [
        ShowWelcome,
        ShowShortcuts,
        ShowCommands,
        ShowNotificationStatus,
        ShowWelcomeTips,
        ReportIssue,
        ShowLogs
    ]
);

// The View menu's font size items (every window: they change the setting) and the Window menu's
// (the key fuxx window).
actions!(view, [Bigger, Smaller, ActualSize]);
actions!(window, [Minimize, Zoom]);

// The Edit menu's Cut and Select All. Nothing in fuxx handles them: their items work only
// through their macOS selectors (`cut:`, `selectAll:`), which a browser's web view answers.
actions!(edit, [Cut, SelectAll]);

/// The Edit menu: Cut, Copy, Paste and Select All, each also its standard macOS selector, sent
/// to the key window's first responder. In a browser window, the web view takes them. In
/// fuxx's window, GPUI handles the keys first (the terminal's ⌘C and ⌘V, as before), and the
/// items do what their GPUI action does there: Copy and Paste the terminal's, the others
/// nothing. Undo and Redo aren't here: GPUI sends them to itself, never to the web view, so
/// the browser window takes ⌘Z and ⇧⌘Z itself.
fn edit_menu() -> Menu {
    use fuxx_terminal_ui::actions::Paste;
    Menu::new("Edit").items([
        MenuItem::os_action("Cut", Cut, OsAction::Cut),
        MenuItem::os_action("Copy", Copy, OsAction::Copy),
        MenuItem::os_action("Paste", Paste, OsAction::Paste),
        MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
    ])
}

/// ⌘T (a new tab in the focused pane, where its terminal is), ⇧⌘T (one fresh in the
/// workspace's folder) and ⌘N (a new workspace).
pub(crate) fn new_bindings() -> [KeyBinding; 3] {
    [
        KeyBinding::new("cmd-t", NewTab, None),
        KeyBinding::new("cmd-shift-t", NewTabInWorkspaceFolder, None),
        KeyBinding::new("cmd-n", NewWorkspace, None),
    ]
}

/// Every key binding but ⌘T / ⌘N (`new_bindings`). Order matters where two bindings of a key
/// are equally deep in the focused element's key contexts: the later one wins. So a browser
/// tab's page keys come after fuxx's own.
/// The PC keyboard's context-menu key as macOS names it (`NSMenuFunctionKey`): GPUI passes its
/// character through as the key, having no name of its own for it.
const MENU_KEY: &str = "\u{f735}";

pub(crate) fn key_bindings() -> Vec<KeyBinding> {
    use fuxx_browser_ui::tab as browser_tab;
    use fuxx_terminal_ui::actions::{
        CopyCommandOutput, NextCommand, Paste, PrevCommand, ScrollPageDown, ScrollPageUp,
    };
    let mut bindings = vec![
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-,", OpenPreferences, None),
        KeyBinding::new("cmd-o", NewSessionInFolder, None),
        KeyBinding::new("cmd-shift-s", NewSshSession, None),
        KeyBinding::new("cmd-shift-b", OpenBrowser, None),
        KeyBinding::new("cmd-w", CloseSession, None),
        KeyBinding::new("cmd-r", RenameSession, None),
        // macOS reports cmd-shift-] as key "}" (shift folded into the character).
        KeyBinding::new("cmd-}", NextSession, None),
        KeyBinding::new("cmd-{", PrevSession, None),
        KeyBinding::new("cmd-1", SelectSession1, None),
        KeyBinding::new("cmd-2", SelectSession2, None),
        KeyBinding::new("cmd-3", SelectSession3, None),
        KeyBinding::new("cmd-4", SelectSession4, None),
        KeyBinding::new("cmd-5", SelectSession5, None),
        KeyBinding::new("cmd-6", SelectSession6, None),
        KeyBinding::new("cmd-7", SelectSession7, None),
        KeyBinding::new("cmd-8", SelectSession8, None),
        KeyBinding::new("cmd-9", SelectSession9, None),
        KeyBinding::new("ctrl-cmd-1", LaunchPreset1, None),
        KeyBinding::new("ctrl-cmd-2", LaunchPreset2, None),
        KeyBinding::new("ctrl-cmd-3", LaunchPreset3, None),
        KeyBinding::new("ctrl-cmd-4", LaunchPreset4, None),
        KeyBinding::new("ctrl-cmd-5", LaunchPreset5, None),
        KeyBinding::new("ctrl-cmd-6", LaunchPreset6, None),
        KeyBinding::new("ctrl-cmd-7", LaunchPreset7, None),
        KeyBinding::new("ctrl-cmd-8", LaunchPreset8, None),
        KeyBinding::new("ctrl-cmd-9", LaunchPreset9, None),
        KeyBinding::new("cmd-d", SplitRight, None),
        KeyBinding::new("cmd-shift-d", SplitDown, None),
        KeyBinding::new("cmd-alt-left", FocusPaneLeft, None),
        KeyBinding::new("cmd-alt-right", FocusPaneRight, None),
        KeyBinding::new("cmd-alt-up", FocusPaneUp, None),
        KeyBinding::new("cmd-alt-down", FocusPaneDown, None),
        KeyBinding::new("cmd-[", PrevPane, None),
        KeyBinding::new("cmd-]", NextPane, None),
        KeyBinding::new("ctrl-cmd-=", EqualizePanes, None),
        KeyBinding::new("cmd-\\", ToggleSidebar, None),
        KeyBinding::new("alt-cmd-\\", ToggleRightSidebar, None),
        KeyBinding::new("cmd-shift-u", NextNeedingYou, None),
        // Batch 3, chore 8: the oldest question an agent waits on.
        KeyBinding::new("cmd-shift-a", AnswerWaitingQuestion, None),
        KeyBinding::new("cmd-k", OpenPalette, None),
        KeyBinding::new("cmd-p", OpenSwitcher, None),
        KeyBinding::new("cmd-/", ShowShortcuts, None),
        // The first binding is the one a menu shows: ⌘=, with ⌘+ (shift-=) as well.
        KeyBinding::new("cmd-=", Bigger, None),
        KeyBinding::new("cmd-+", Bigger, None),
        KeyBinding::new("cmd--", Smaller, None),
        KeyBinding::new("cmd-0", ActualSize, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-m", Minimize, None),
        // Terminal pane only. Bindings run before the pane's own key handler.
        KeyBinding::new("cmd-c", Copy, Some("Terminal")),
        KeyBinding::new("cmd-v", Paste, Some("Terminal")),
        KeyBinding::new("shift-pageup", ScrollPageUp, Some("Terminal")),
        KeyBinding::new("cmd-up", ScrollPageUp, Some("Terminal")),
        KeyBinding::new("shift-pagedown", ScrollPageDown, Some("Terminal")),
        KeyBinding::new("cmd-down", ScrollPageDown, Some("Terminal")),
        // Command blocks (M11l): jump between commands, copy the output.
        KeyBinding::new("cmd-shift-up", PrevCommand, Some("Terminal")),
        KeyBinding::new("cmd-shift-down", NextCommand, Some("Terminal")),
        KeyBinding::new("cmd-shift-c", CopyCommandOutput, Some("Terminal")),
        // ⌃Tab / ⌃⇧Tab: the focused pane's next / previous tab. Taken from the terminal
        // program (it got nothing for them before: `keys` sends no bytes for ⌃Tab), as
        // terminals with tabs do.
        KeyBinding::new("ctrl-tab", NextTab, Some("Terminal")),
        KeyBinding::new("ctrl-shift-tab", PrevTab, Some("Terminal")),
        // A browser tab: ⌘L to its address field, ⌃Tab / ⌃⇧Tab as in a terminal; ↑ / ↓
        // move through the field's suggestions, and an address is pasted.
        KeyBinding::new("cmd-l", browser_tab::FocusAddress, Some("BrowserTab")),
        KeyBinding::new("ctrl-tab", NextTab, Some("BrowserTab")),
        KeyBinding::new("ctrl-shift-tab", PrevTab, Some("BrowserTab")),
        // A file tab: ⌘F finds in the file, ⌘G / ⇧⌘G step through the matches, Esc closes the
        // find bar (in its box, the box's Esc does), ⌘C copies the selection, ⌃Tab / ⌃⇧Tab as
        // in a terminal. Its own keys, so terminals and browser tabs keep theirs.
        KeyBinding::new("cmd-f", file_tab::Find, Some("FileTab")),
        KeyBinding::new("cmd-g", file_tab::FindNext, Some("FileTab")),
        KeyBinding::new("cmd-shift-g", file_tab::FindPrev, Some("FileTab")),
        KeyBinding::new("escape", file_tab::CloseFind, Some("FileTab")),
        // M11ah: fold and unfold the block the current line is in.
        KeyBinding::new("alt-cmd-[", file_tab::FoldHere, Some("FileTab")),
        KeyBinding::new("alt-cmd-]", file_tab::UnfoldHere, Some("FileTab")),
        // M11ah: ⌥↑ / ⌥↓ jump to the previous / next change (a terminal keeps ⌥↑ / ⌥↓).
        KeyBinding::new("alt-up", file_tab::PrevChange, Some("FileTab")),
        KeyBinding::new("alt-down", file_tab::NextChange, Some("FileTab")),
        KeyBinding::new("cmd-c", Copy, Some("FileTab")),
        // M11ag: ⌘↵ asks the agent about the selected code (not in the find box).
        KeyBinding::new(
            "cmd-enter",
            file_tab::AskAgent,
            Some("FileTab && !NameInput"),
        ),
        KeyBinding::new("ctrl-tab", NextTab, Some("FileTab")),
        KeyBinding::new("ctrl-shift-tab", PrevTab, Some("FileTab")),
        KeyBinding::new("up", browser_tab::SuggestPrev, Some("AddressField")),
        KeyBinding::new("down", browser_tab::SuggestNext, Some("AddressField")),
        // The sidebar's rename box only; other keys type into it.
        // Chore 53: every text box's ⌘C, ⌘X and ⌘V (they used to be bound box by box, ⌘V
        // only, and the file tab's find box and others had none).
        KeyBinding::new("cmd-c", name_input::Copy, Some("NameInput")),
        KeyBinding::new("cmd-x", name_input::Cut, Some("NameInput")),
        KeyBinding::new("cmd-v", name_input::Paste, Some("NameInput")),
        KeyBinding::new("backspace", name_input::Backspace, Some("NameInput")),
        // ⌘Z / ⇧⌘Z in every text field (the 2026-11-24 chores).
        KeyBinding::new("cmd-z", name_input::Undo, Some("NameInput")),
        KeyBinding::new("cmd-shift-z", name_input::Redo, Some("NameInput")),
        KeyBinding::new("cmd-backspace", name_input::Clear, Some("NameInput")),
        KeyBinding::new("enter", name_input::Confirm, Some("NameInput")),
        // M11aq: ⌘↵ in the Changes tab's commit field commits (Enter alone does nothing there).
        KeyBinding::new("cmd-enter", commit_line::CommitStaged, Some("CommitInput")),
        // The caret (2026-11-10): ← → by character, ⌥ by word, ⌘ (or Home / End) to an end,
        // ⇧ selecting; ⌦ erases forward, ⌘A selects all.
        KeyBinding::new("left", name_input::MoveLeft, Some("NameInput")),
        KeyBinding::new("right", name_input::MoveRight, Some("NameInput")),
        KeyBinding::new("alt-left", name_input::WordLeft, Some("NameInput")),
        KeyBinding::new("alt-right", name_input::WordRight, Some("NameInput")),
        KeyBinding::new("cmd-left", name_input::LineStart, Some("NameInput")),
        KeyBinding::new("cmd-right", name_input::LineEnd, Some("NameInput")),
        KeyBinding::new("home", name_input::LineStart, Some("NameInput")),
        KeyBinding::new("end", name_input::LineEnd, Some("NameInput")),
        KeyBinding::new("shift-left", name_input::SelectLeft, Some("NameInput")),
        KeyBinding::new("shift-right", name_input::SelectRight, Some("NameInput")),
        KeyBinding::new(
            "alt-shift-left",
            name_input::SelectWordLeft,
            Some("NameInput"),
        ),
        KeyBinding::new(
            "alt-shift-right",
            name_input::SelectWordRight,
            Some("NameInput"),
        ),
        KeyBinding::new(
            "cmd-shift-left",
            name_input::SelectToStart,
            Some("NameInput"),
        ),
        KeyBinding::new(
            "cmd-shift-right",
            name_input::SelectToEnd,
            Some("NameInput"),
        ),
        KeyBinding::new("delete", name_input::Delete, Some("NameInput")),
        KeyBinding::new("cmd-a", name_input::SelectAll, Some("NameInput")),
        KeyBinding::new("escape", name_input::Cancel, Some("NameInput")),
        // The SSH host picker: its box is a NameInput (Enter, Escape above); these keys
        // move through the hosts and choose.
        KeyBinding::new(
            "up",
            fuxx_terminal_ui::host_picker::SelectPrev,
            Some("HostPicker"),
        ),
        KeyBinding::new(
            "down",
            fuxx_terminal_ui::host_picker::SelectNext,
            Some("HostPicker"),
        ),
        // The agent box's folder picker (the 2026-11-25 chores): ↑/↓ move, ⌘1…⌘8 open Recent's.
        KeyBinding::new("up", agent_tab::FolderUp, Some("FolderPicker > NameInput")),
        KeyBinding::new(
            "down",
            agent_tab::FolderDown,
            Some("FolderPicker > NameInput"),
        ),
        KeyBinding::new(
            "cmd-1",
            agent_tab::FolderPick1,
            Some("FolderPicker > NameInput"),
        ),
        KeyBinding::new(
            "cmd-2",
            agent_tab::FolderPick2,
            Some("FolderPicker > NameInput"),
        ),
        KeyBinding::new(
            "cmd-3",
            agent_tab::FolderPick3,
            Some("FolderPicker > NameInput"),
        ),
        KeyBinding::new(
            "cmd-4",
            agent_tab::FolderPick4,
            Some("FolderPicker > NameInput"),
        ),
        KeyBinding::new(
            "cmd-5",
            agent_tab::FolderPick5,
            Some("FolderPicker > NameInput"),
        ),
        KeyBinding::new(
            "cmd-6",
            agent_tab::FolderPick6,
            Some("FolderPicker > NameInput"),
        ),
        KeyBinding::new(
            "cmd-7",
            agent_tab::FolderPick7,
            Some("FolderPicker > NameInput"),
        ),
        KeyBinding::new(
            "cmd-8",
            agent_tab::FolderPick8,
            Some("FolderPicker > NameInput"),
        ),
        KeyBinding::new(
            "tab",
            fuxx_terminal_ui::host_picker::ToggleTmux,
            Some("HostPicker"),
        ),
        KeyBinding::new(
            "alt-enter",
            fuxx_terminal_ui::host_picker::OpenWithTmux,
            Some("HostPicker"),
        ),
        // The command palette: its box is a NameInput too; these keys move through its list
        // and change its scope.
        KeyBinding::new("up", palette::SelectPrev, Some("Palette")),
        KeyBinding::new("down", palette::SelectNext, Some("Palette")),
        KeyBinding::new("tab", palette::NextScope, Some("Palette")),
        KeyBinding::new("shift-tab", palette::PrevScope, Some("Palette")),
        // The pane bar's + menu (chore 2026-11-23): its box is a NameInput too; ↑↓ move the
        // light, ←→ along the icon row while it's lit (later than the caret's ←→, so they win
        // there; elsewhere they stay the caret's).
        KeyBinding::new("up", new_tab::SelectPrev, Some("NewTabMenu")),
        KeyBinding::new("down", new_tab::SelectNext, Some("NewTabMenu")),
        KeyBinding::new(
            "left",
            new_tab::IconPrev,
            Some("(NewTabMenu && icons) > NameInput"),
        ),
        KeyBinding::new(
            "right",
            new_tab::IconNext,
            Some("(NewTabMenu && icons) > NameInput"),
        ),
        // The New Tab page, the same keys; ←→ are the caret's only once something is typed.
        KeyBinding::new("up", new_tab::SelectPrev, Some("NewTabPage")),
        KeyBinding::new("down", new_tab::SelectNext, Some("NewTabPage")),
        KeyBinding::new(
            "left",
            new_tab::IconPrev,
            Some("(NewTabPage && icons) > NameInput"),
        ),
        KeyBinding::new(
            "right",
            new_tab::IconNext,
            Some("(NewTabPage && icons) > NameInput"),
        ),
        // The branch switcher: its box is a NameInput too; these keys move through its list.
        KeyBinding::new("up", branch_switcher::SelectPrev, Some("BranchSwitcher")),
        KeyBinding::new("down", branch_switcher::SelectNext, Some("BranchSwitcher")),
        // M11bp: ← → and ⇥ are the box's but where the popup says so (`BranchSwitcher::context`).
        KeyBinding::new(
            "cmd-enter",
            branch_switcher::InWorktree,
            Some("BranchSwitcher"),
        ),
        KeyBinding::new(
            "tab",
            branch_switcher::Flip,
            Some("(BranchSwitcher && naming) > NameInput"),
        ),
        KeyBinding::new(
            "left",
            branch_switcher::Left,
            Some("(BranchSwitcher && (menu || tree)) > NameInput"),
        ),
        KeyBinding::new(
            "right",
            branch_switcher::Right,
            Some("(BranchSwitcher && (atend || tree)) > NameInput"),
        ),
        // The Help panel: its box is a NameInput too; these keys scroll its list a row.
        KeyBinding::new("up", help_panel::ScrollUp, Some("HelpPanel")),
        KeyBinding::new("down", help_panel::ScrollDown, Some("HelpPanel")),
        // The right sidebar's Files panel (its tree and its filter box, a NameInput whose Enter
        // and Escape are above): move, open and close folders, open a file, back to the pane.
        // ← → only in the tree: from the box they'd change it out of sight.
        KeyBinding::new("up", files_panel::SelectPrev, Some("FileTree")),
        KeyBinding::new("down", files_panel::SelectNext, Some("FileTree")),
        KeyBinding::new(
            "right",
            files_panel::ExpandSelected,
            Some("FileTree && !NameInput"),
        ),
        KeyBinding::new(
            "left",
            files_panel::CollapseSelected,
            Some("FileTree && !NameInput"),
        ),
        KeyBinding::new("enter", files_panel::OpenSelected, Some("FileTree")),
        // Batch 3, chore 7: the Files menu's keys, in the tree (not its boxes).
        KeyBinding::new(
            "alt-cmd-c",
            files_panel::CopyPath,
            Some("FileTree && !NameInput"),
        ),
        KeyBinding::new(
            "alt-shift-cmd-c",
            files_panel::CopyRelativePath,
            Some("FileTree && !NameInput"),
        ),
        KeyBinding::new(
            "cmd-backspace",
            files_panel::TrashSelected,
            Some("FileTree && !NameInput"),
        ),
        KeyBinding::new(
            "cmd-z",
            files_panel::PutBack,
            Some("FileTree && !NameInput"),
        ),
        KeyBinding::new("escape", files_panel::BackToPane, Some("FileTree")),
        // A sidebar row's tab menu: Escape closes it.
        KeyBinding::new("escape", tab_menu::Dismiss, Some("TabMenu")),
        // The shared right-click menu (batch 3, chore 4): ↑↓ move its light, ↩ chooses, Esc
        // closes; ⇧F10 (or the context-menu key) opens it from the keyboard where you are.
        KeyBinding::new("up", workspace_menu::MenuUp, Some("ContextMenu")),
        KeyBinding::new("down", workspace_menu::MenuDown, Some("ContextMenu")),
        KeyBinding::new("enter", workspace_menu::MenuChoose, Some("ContextMenu")),
        KeyBinding::new("escape", workspace_menu::MenuDismiss, Some("ContextMenu")),
        KeyBinding::new("shift-f10", ShowMenu, Some("Terminal")),
        KeyBinding::new("shift-f10", ShowMenu, Some("FileTab")),
        KeyBinding::new("shift-f10", ShowMenu, Some("FileTree")),
        KeyBinding::new(MENU_KEY, ShowMenu, Some("Terminal")),
        KeyBinding::new(MENU_KEY, ShowMenu, Some("FileTab")),
        KeyBinding::new(MENU_KEY, ShowMenu, Some("FileTree")),
        // Wave 3: the agent tab's box (its Cut / Copy / Paste / Select All menu at the caret).
        KeyBinding::new("shift-f10", ShowMenu, Some("Composer")),
        KeyBinding::new(MENU_KEY, ShowMenu, Some("Composer")),
        // Only so the Edit menu shows ⌘X and ⌘A: no element in fuxx has this context, so
        // these keys never reach the actions (see `edit_menu`).
        KeyBinding::new("cmd-x", Cut, Some("EditMenuOnly")),
        KeyBinding::new("cmd-a", SelectAll, Some("EditMenuOnly")),
        // The Edit menu doesn't supply "Emoji & Symbols", so bind its shortcut here.
        KeyBinding::new(
            "ctrl-cmd-space",
            name_input::ShowCharacterPalette,
            Some("NameInput"),
        ),
        // The agent tab's message box: Enter sends, ⇧Enter is a newline, Esc stops the agent.
        KeyBinding::new("enter", composer::Send, Some("Composer")),
        KeyBinding::new("cmd-z", composer::Undo, Some("Composer")),
        KeyBinding::new("cmd-shift-z", composer::Redo, Some("Composer")),
        KeyBinding::new("shift-enter", composer::Newline, Some("Composer")),
        KeyBinding::new("escape", composer::Stop, Some("Composer")),
        KeyBinding::new("backspace", composer::Backspace, Some("Composer")),
        KeyBinding::new("cmd-backspace", composer::Clear, Some("Composer")),
        KeyBinding::new("delete", composer::Delete, Some("Composer")),
        // The shell line's editing keys (zsh's emacs keys; ⌥⌫ as the terminal sends it).
        KeyBinding::new("alt-backspace", composer::DeleteWordLeft, Some("Composer")),
        KeyBinding::new("ctrl-w", composer::DeleteWordLeft, Some("Composer")),
        KeyBinding::new("ctrl-u", composer::Clear, Some("Composer")),
        KeyBinding::new("ctrl-k", composer::DeleteToLineEnd, Some("Composer")),
        KeyBinding::new("ctrl-a", composer::LineStart, Some("Composer")),
        KeyBinding::new("ctrl-e", composer::LineEnd, Some("Composer")),
        KeyBinding::new("ctrl-b", composer::MoveLeft, Some("Composer")),
        KeyBinding::new("ctrl-f", composer::MoveRight, Some("Composer")),
        KeyBinding::new("ctrl-p", composer::MoveUp, Some("Composer")),
        KeyBinding::new("ctrl-n", composer::MoveDown, Some("Composer")),
        KeyBinding::new("ctrl-h", composer::Backspace, Some("Composer")),
        KeyBinding::new("ctrl-d", composer::Delete, Some("Composer")),
        KeyBinding::new("left", composer::MoveLeft, Some("Composer")),
        KeyBinding::new("right", composer::MoveRight, Some("Composer")),
        KeyBinding::new("up", composer::MoveUp, Some("Composer")),
        KeyBinding::new("down", composer::MoveDown, Some("Composer")),
        KeyBinding::new("alt-left", composer::WordLeft, Some("Composer")),
        KeyBinding::new("alt-right", composer::WordRight, Some("Composer")),
        KeyBinding::new("cmd-left", composer::LineStart, Some("Composer")),
        KeyBinding::new("cmd-right", composer::LineEnd, Some("Composer")),
        KeyBinding::new("home", composer::LineStart, Some("Composer")),
        KeyBinding::new("end", composer::LineEnd, Some("Composer")),
        KeyBinding::new("shift-left", composer::SelectLeft, Some("Composer")),
        KeyBinding::new("shift-right", composer::SelectRight, Some("Composer")),
        KeyBinding::new("shift-up", composer::SelectUp, Some("Composer")),
        KeyBinding::new("shift-down", composer::SelectDown, Some("Composer")),
        KeyBinding::new("alt-shift-left", composer::SelectWordLeft, Some("Composer")),
        KeyBinding::new(
            "alt-shift-right",
            composer::SelectWordRight,
            Some("Composer"),
        ),
        KeyBinding::new("cmd-shift-left", composer::SelectToStart, Some("Composer")),
        KeyBinding::new("cmd-shift-right", composer::SelectToEnd, Some("Composer")),
        KeyBinding::new("cmd-a", composer::SelectAll, Some("Composer")),
        KeyBinding::new("cmd-c", composer::Copy, Some("Composer")),
        KeyBinding::new("cmd-x", composer::Cut, Some("Composer")),
        KeyBinding::new("cmd-v", composer::Paste, Some("Composer")),
        KeyBinding::new(
            "ctrl-cmd-space",
            composer::ShowCharacterPalette,
            Some("Composer"),
        ),
        // The agent's guess at your next message (a chore after M11ar): Tab takes it into the
        // empty box; otherwise Tab goes on (the lists' Complete, bound after this, wins).
        KeyBinding::new("tab", composer::TakeSuggestion, Some("Composer")),
        // Prompt history in the agent tab's box: ↑ on the first row recalls the older prompt,
        // ↓ on the last the newer; elsewhere they move the caret (the handler hands them on).
        // After the plain Composer keys so they come first; before the lists' so those win.
        KeyBinding::new("up", agent_tab::HistoryUp, Some("AgentTab > Composer")),
        KeyBinding::new("down", agent_tab::HistoryDown, Some("AgentTab > Composer")),
        KeyBinding::new("ctrl-p", agent_tab::HistoryUp, Some("AgentTab > Composer")),
        KeyBinding::new(
            "ctrl-n",
            agent_tab::HistoryDown,
            Some("AgentTab > Composer"),
        ),
        // The agent tab's `@` file list and `/` list, while one is open over the composer.
        // The tool modal (spec A §B): Esc backs out or closes, ↑/↓ walk the tools.
        KeyBinding::new("escape", agent_tab::ModalBack, Some("AgentToolModal")),
        // M11ar: step between Main and the subagents' pills.
        KeyBinding::new("alt-cmd-[", agent_tab::PrevLane, Some("AgentTab")),
        KeyBinding::new("alt-cmd-]", agent_tab::NextLane, Some("AgentTab")),
        // ⇧Tab: the next mode, as the mode chip would choose it.
        KeyBinding::new("shift-tab", agent_tab::CycleMode, Some("AgentTab")),
        KeyBinding::new("escape", agent_tab::CloseImage, Some("AgentImageView")),
        KeyBinding::new("up", agent_tab::ModalPrev, Some("AgentToolModal")),
        KeyBinding::new("down", agent_tab::ModalNext, Some("AgentToolModal")),
        KeyBinding::new("up", agent_tab::AtUp, Some("AtPopup > Composer")),
        KeyBinding::new("down", agent_tab::AtDown, Some("AtPopup > Composer")),
        KeyBinding::new("ctrl-p", agent_tab::AtUp, Some("AtPopup > Composer")),
        KeyBinding::new("ctrl-n", agent_tab::AtDown, Some("AtPopup > Composer")),
        KeyBinding::new("tab", composer::Complete, Some("AtPopup > Composer")),
        // The rewind pick (batch 3, chore 2: Esc Esc in the empty box), after the box's keys so
        // they win while it is on.
        KeyBinding::new("up", agent_tab::PickUp, Some("RewindPick > Composer")),
        KeyBinding::new("down", agent_tab::PickDown, Some("RewindPick > Composer")),
        KeyBinding::new(
            "enter",
            agent_tab::PickRewind,
            Some("RewindPick > Composer"),
        ),
        KeyBinding::new(
            "cmd-enter",
            agent_tab::PickFork,
            Some("RewindPick > Composer"),
        ),
        KeyBinding::new("cmd-c", agent_tab::PickCopy, Some("RewindPick > Composer")),
        KeyBinding::new(
            "escape",
            agent_tab::PickLeave,
            Some("RewindPick > Composer"),
        ),
        // The agent's question card (batch 3, chore 8), while it has the keys and the box is
        // empty: after the box's keys so they win. Letters stay the box's (its Other).
        // A busy step's tracks (the agent activity chore): only while its group has the keys.
        KeyBinding::new("left", agent_tab::TrackPrev, Some("AgentTracks")),
        KeyBinding::new("right", agent_tab::TrackNext, Some("AgentTracks")),
        KeyBinding::new("enter", agent_tab::TrackOpen, Some("AgentTracks")),
        KeyBinding::new("escape", agent_tab::TrackLeave, Some("AgentTracks")),
        KeyBinding::new(
            "alt-up",
            agent_tab::FocusTracks,
            Some("AgentTab > Composer"),
        ),
        // ⌥⌘P: the plan's tasks (the 2026-11-24 chores).
        KeyBinding::new("cmd-alt-p", agent_tab::TogglePlan, Some("AgentTab")),
        KeyBinding::new("up", agent_tab::AskUp, Some("AgentAsk > Composer")),
        KeyBinding::new("down", agent_tab::AskDown, Some("AgentAsk > Composer")),
        KeyBinding::new("left", agent_tab::AskPrev, Some("AgentAsk > Composer")),
        KeyBinding::new("right", agent_tab::AskNext, Some("AgentAsk > Composer")),
        KeyBinding::new("space", agent_tab::AskSpace, Some("AgentAsk > Composer")),
        KeyBinding::new("enter", agent_tab::AskEnter, Some("AgentAsk > Composer")),
        KeyBinding::new("tab", agent_tab::AskToBox, Some("AgentAsk > Composer")),
        KeyBinding::new("escape", agent_tab::AskSkip, Some("AgentAsk > Composer")),
        KeyBinding::new("1", agent_tab::AskPick1, Some("AgentAsk > Composer")),
        KeyBinding::new("2", agent_tab::AskPick2, Some("AgentAsk > Composer")),
        KeyBinding::new("3", agent_tab::AskPick3, Some("AgentAsk > Composer")),
        KeyBinding::new("4", agent_tab::AskPick4, Some("AgentAsk > Composer")),
        KeyBinding::new("5", agent_tab::AskPick5, Some("AgentAsk > Composer")),
        KeyBinding::new("6", agent_tab::AskPick6, Some("AgentAsk > Composer")),
        KeyBinding::new("7", agent_tab::AskPick7, Some("AgentAsk > Composer")),
        KeyBinding::new("8", agent_tab::AskPick8, Some("AgentAsk > Composer")),
        KeyBinding::new("9", agent_tab::AskPick9, Some("AgentAsk > Composer")),
    ];
    bindings.extend(browser_tab::page_bindings());
    bindings
}

/// ⌥⌘Q, "Quit fuxx and End All Sessions": bound only with persistent sessions on (`main`), and
/// listed in Keyboard Shortcuts only then.
pub(crate) fn persistent_bindings() -> [KeyBinding; 1] {
    [KeyBinding::new("alt-cmd-q", QuitAndEndSessions, None)]
}

/// The File menu's first two items; the menu shows each one's binding.
fn new_items() -> [MenuItem; 2] {
    [
        MenuItem::action("New Workspace", NewWorkspace),
        MenuItem::action("New Tab", NewTab),
    ]
}

/// The File menu: new workspaces and tabs (and each agent preset's), the workspace's own items,
/// going places, the browser, closing, Preferences.
fn file_menu(preset_items: Vec<MenuItem>) -> Menu {
    let [new_workspace, new_tab] = new_items();
    Menu::new("File").items([
        new_workspace,
        new_tab,
        MenuItem::action("New Tab in Workspace Folder", NewTabInWorkspaceFolder),
        MenuItem::action("New Workspace in Folder\u{2026}", NewSessionInFolder),
        MenuItem::action("New SSH Workspace\u{2026}", NewSshSession),
        MenuItem::submenu(Menu::new("New Agent Workspace").items(preset_items)),
        MenuItem::action("Rename Workspace\u{2026}", RenameSession),
        MenuItem::action("Move Workspace Up", MoveSessionUp),
        MenuItem::action("Move Workspace Down", MoveSessionDown),
        MenuItem::separator(),
        MenuItem::action("Command Palette\u{2026}", OpenPalette),
        MenuItem::action("Go to Workspace\u{2026}", OpenSwitcher),
        MenuItem::action("Go to What Needs You", NextNeedingYou),
        MenuItem::separator(),
        MenuItem::action("Open Browser\u{2026}", OpenBrowser),
        MenuItem::separator(),
        MenuItem::action("Close Tab", CloseSession),
        MenuItem::separator(),
        MenuItem::action("Preferences\u{2026}", OpenPreferences),
    ])
}

/// The View menu: the sidebar, and the font size (written to the settings file, as Preferences
/// does).
fn view_menu() -> Menu {
    Menu::new("View").items([
        MenuItem::action("Toggle Sidebar", ToggleSidebar),
        MenuItem::action("Toggle Right Sidebar", ToggleRightSidebar),
        MenuItem::separator(),
        MenuItem::action("Bigger", Bigger),
        MenuItem::action("Smaller", Smaller),
        MenuItem::action("Actual Size", ActualSize),
    ])
}

/// The Window menu: Minimize and Zoom, for the key fuxx window.
fn window_menu() -> Menu {
    Menu::new("Window").items([
        MenuItem::action("Minimize", Minimize),
        MenuItem::action("Zoom", Zoom),
    ])
}

/// Run `f` on the key fuxx window. Deferred: a menu action runs while that window is checked out
/// of the app, so it can't be updated until the action is over (see `preferences`).
fn with_key_window(cx: &mut App, f: fn(&mut gpui::Window)) {
    cx.defer(move |cx| {
        if let Some(window) = cx.active_window() {
            window.update(cx, |_, window, _| f(window)).ok();
        }
    });
}

/// Run `f` on the main fuxx window a Help item goes to (`help_menu::help_target`), brought to
/// the front if another window (Preferences, a popped-out page) is key; nothing when there is
/// none. `f` is told whether that window was already key. Deferred, as `with_key_window` is.
pub(crate) fn with_help_window(
    cx: &mut App,
    f: impl FnOnce(&mut Workspace, bool, &mut gpui::Window, &mut gpui::Context<Workspace>) + 'static,
) {
    cx.defer(move |cx| {
        let key = cx.active_window();
        let windows = cx.windows();
        let facts: Vec<(bool, bool)> = windows
            .iter()
            .map(|w| (w.downcast::<Workspace>().is_some(), Some(*w) == key))
            .collect();
        let Some(at) = help_menu::help_target(&facts) else {
            return;
        };
        let Some(handle) = windows[at].downcast::<Workspace>() else {
            return;
        };
        let was_key = facts[at].1;
        handle
            .update(cx, |workspace, window, cx| {
                if !was_key {
                    window.activate_window();
                }
                f(workspace, was_key, window, cx)
            })
            .ok();
    });
}

/// Notifications Status…'s sheet (`help_menu::status_message`) on the main fuxx window, for what
/// macOS said; its Open System Settings opens fuxx's page there.
fn show_notification_status(
    bundled: bool,
    permission: Option<native_notify::Permission>,
    cx: &mut App,
) {
    let message = help_menu::status_message(bundled, permission);
    with_help_window(cx, move |_, _, window, cx| {
        let answer = window.prompt(
            PromptLevel::Info,
            message.title,
            Some(message.detail),
            message.buttons,
            cx,
        );
        let settings = message.settings_button;
        cx.spawn(async move |_, cx| {
            if settings.is_some() && answer.await.ok() == settings {
                cx.update(|cx| cx.open_url(help_menu::NOTIFICATION_SETTINGS_URL));
            }
        })
        .detach();
    });
}

/// The File-menu item for preset `n` (0-based), bound to its `LaunchPresetN`.
fn preset_item(n: usize, name: &str) -> Option<MenuItem> {
    let name = name.to_string();
    Some(match n {
        0 => MenuItem::action(name, LaunchPreset1),
        1 => MenuItem::action(name, LaunchPreset2),
        2 => MenuItem::action(name, LaunchPreset3),
        3 => MenuItem::action(name, LaunchPreset4),
        4 => MenuItem::action(name, LaunchPreset5),
        5 => MenuItem::action(name, LaunchPreset6),
        6 => MenuItem::action(name, LaunchPreset7),
        7 => MenuItem::action(name, LaunchPreset8),
        8 => MenuItem::action(name, LaunchPreset9),
        _ => return None,
    })
}

/// Set the menu bar. `keep_running`: `None` with persistence off; else how many sessions keep
/// running after Quit, which the Quit item says, and "Quit fuxx and End All Sessions" is there.
/// Called again when that number changes (GPUI rebuilds the whole bar). After the key bindings:
/// a menu shows the shortcut bound when the menus are set.
pub(crate) fn set_menus(cx: &App, keep_running: Option<usize>) {
    let preset_items: Vec<MenuItem> = cx
        .global::<PresetSettings>()
        .presets
        .iter()
        .enumerate()
        .filter_map(|(n, preset)| preset_item(n, &preset.name))
        .collect();
    cx.set_menus(menu_bar(app_items(keep_running), preset_items));
    help_menu::mark_help_menu();
}

/// The fuxx menu: Check for Updates…, Hide fuxx, then Quit (see `set_menus` for `keep_running`).
fn app_items(keep_running: Option<usize>) -> Vec<MenuItem> {
    let mut items = vec![
        MenuItem::action("Check for Updates\u{2026}", CheckForUpdates),
        MenuItem::separator(),
        MenuItem::action("Hide fuxx", Hide),
        MenuItem::separator(),
        MenuItem::action(quit_title(keep_running.unwrap_or(0)), Quit),
    ];
    if keep_running.is_some() {
        items.push(MenuItem::action(
            "Quit fuxx and End All Sessions",
            QuitAndEndSessions,
        ));
    }
    items
}

/// The menu bar, left to right: fuxx · File · Edit · Pane · View · Window · Help.
fn menu_bar(app_items: Vec<MenuItem>, preset_items: Vec<MenuItem>) -> [Menu; 7] {
    [
        Menu::new("fuxx").items(app_items),
        file_menu(preset_items),
        edit_menu(),
        Menu::new("Pane").items([
            MenuItem::action("Split Right", SplitRight),
            MenuItem::action("Split Down", SplitDown),
            MenuItem::separator(),
            MenuItem::action("Previous Pane", PrevPane),
            MenuItem::action("Next Pane", NextPane),
            MenuItem::action("Focus Pane Left", FocusPaneLeft),
            MenuItem::action("Focus Pane Right", FocusPaneRight),
            MenuItem::action("Focus Pane Up", FocusPaneUp),
            MenuItem::action("Focus Pane Down", FocusPaneDown),
            MenuItem::separator(),
            MenuItem::action("Equalize Panes", EqualizePanes),
        ]),
        view_menu(),
        window_menu(),
        help_menu::menu(),
    ]
}

/// Every action item's action name in the menu bar, submenus included (each agent preset's item
/// as if all nine were set, "Quit fuxx and End All Sessions" as with persistent sessions on): what
/// the palette's parity test checks against.
#[cfg(test)]
pub(crate) fn menu_action_names() -> Vec<String> {
    fn walk(items: &[MenuItem], names: &mut Vec<String>) {
        for item in items {
            match item {
                MenuItem::Action { action, .. } => names.push(action.name().to_string()),
                MenuItem::Submenu(menu) => walk(&menu.items, names),
                MenuItem::Separator | MenuItem::SystemMenu(_) => {}
            }
        }
    }
    let presets = (0..9).filter_map(|n| preset_item(n, "preset")).collect();
    let mut names = Vec::new();
    for menu in menu_bar(app_items(Some(0)), presets) {
        walk(&menu.items, &mut names);
    }
    names
}

/// Print an error the way every `fuxx` command does and return its exit code.
fn fail(message: &str, code: i32) -> i32 {
    eprintln!("fuxx: {}", fuxx_base::text::plain_text(message));
    code
}

fn client_failure(err: ClientError) -> i32 {
    match err {
        ClientError::Unreachable(message) => fail(&message, 3),
        ClientError::Api { code, message } => fail(&message, cli::exit_code(&code)),
    }
}

/// The socket `fuxx <command>` and `fuxx mcp` talk to.
fn client_socket() -> Option<PathBuf> {
    let env_socket = std::env::var("FUXX_SOCKET").ok();
    api_client::client_socket_path(env_socket.as_deref(), fuxx_base::paths::home().as_deref())
}

/// `fuxx daemon ...` on the daemon socket (`FUXX_DAEMON_SOCKET`, else under `$HOME`).
fn run_daemon(command: cli::DaemonCommand) -> i32 {
    let env_socket = std::env::var("FUXX_DAEMON_SOCKET").ok();
    let Some(path) =
        daemon::client_socket_path(env_socket.as_deref(), fuxx_base::paths::home().as_deref())
    else {
        return fail(
            "$HOME and FUXX_DAEMON_SOCKET are unset, so the daemon socket can't be found",
            3,
        );
    };
    match command {
        cli::DaemonCommand::Run => {
            daemon::run_command(&path, std::sync::Arc::new(daemon_host::AppHost))
        }
        cli::DaemonCommand::Status => daemon::status_command(&path),
        cli::DaemonCommand::Stop { force } => daemon::stop_command(&path, force),
    }
}

/// How long `fuxx link open` waits for the window's answer (given at once, before any page
/// loads) before it gives up.
const LINK_OPEN_LIMIT: std::time::Duration = std::time::Duration::from_secs(3);

/// Run one `fuxx <command>` against the running app; returns the exit code.
fn run_command(
    command: &str,
    mut request: fuxx_wire::scripting::Request,
    json: bool,
    stream: bool,
) -> i32 {
    if command == "paste" {
        let mut stdin = std::io::stdin();
        if stdin.is_terminal() {
            return fail("pipe text into fuxx paste (e.g. `pbpaste | fuxx paste`)", 2);
        }
        let mut text = String::new();
        if let Err(e) = stdin.read_to_string(&mut text) {
            return fail(&format!("couldn't read standard input: {e}"), 2);
        }
        request.params["text"] = json!(text);
    }
    // The app doesn't know this shell's folder, so a relative `--folder` (or a browser command's path)
    // is resolved here.
    let path_key = match command {
        "new" => Some("folder"),
        "browser screenshot" | "browser upload" => Some("path"),
        _ => None,
    };
    if let Some(key) = path_key
        && let Some(path) = request.params[key].as_str()
        && Path::new(path).is_relative()
        && let Ok(cwd) = std::env::current_dir()
    {
        request.params[key] = json!(cwd.join(path).display().to_string());
    }
    let Some(path) = client_socket() else {
        return fail(
            "$HOME and FUXX_SOCKET are unset, so the fuxx socket can't be found",
            3,
        );
    };
    let mut out = std::io::stdout().lock();
    let mut print = |text: String| -> bool {
        text.is_empty() || writeln!(out, "{text}").and_then(|_| out.flush()).is_ok()
    };

    if !stream {
        // A shim's `fuxx link open` never holds up the program that opened a page: no reply
        // in time is "not reachable", and the shim runs the real `open`.
        let reply = if command == "link open" {
            api_client::call_within(&path, &request, LINK_OPEN_LIMIT)
        } else {
            api_client::call(&path, &request)
        };
        return match reply {
            Ok(result) => {
                print(cli::render(command, &result, json));
                0
            }
            Err(err) => client_failure(err),
        };
    }
    // `events`: every event line until stopped. `wait`: until its one reply line.
    let mut outcome: Option<Result<Value, ClientError>> = None;
    let streamed = api_client::stream(&path, &request, |line| {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return true;
        };
        let is_reply = value.get("result").is_some() || value.get("error").is_some();
        if !is_reply {
            return print(cli::render(command, &value, json));
        }
        match api_client::parse_reply(line) {
            // The subscription's own acknowledgement: keep reading events.
            Ok(_) if command == "events" => true,
            reply => {
                outcome = Some(reply);
                false
            }
        }
    });
    match (streamed, outcome) {
        (Err(err), _) => client_failure(err),
        (Ok(()), Some(Ok(result))) => {
            print(cli::render(command, &result, json));
            0
        }
        (Ok(()), Some(Err(err))) => client_failure(err),
        // `events` ends when fuxx quits; `wait` must have had its reply first.
        (Ok(()), None) if command == "events" => 0,
        (Ok(()), None) => fail("fuxx closed the connection without replying", 3),
    }
}

/// The scripting socket, kept for the app's lifetime; dropping it removes the socket file.
struct Scripting {
    _guard: api_server::ServerGuard,
}

impl Global for Scripting {}

/// Start the scripting socket; its path and requests are for the workspace. With scripting off it
/// still serves the agent tabs' own tools, and nothing else (`Scripting::refuses`). Any failure is
/// one log line, and the app runs without it.
fn start_scripting(cx: &mut App) -> Option<(PathBuf, UnboundedReceiver<api_server::Incoming>)> {
    if !cx.global::<ScriptingSettings>().on {
        eprintln!(
            "[fuxx] scripting: off (scripting = off in the settings); only agent tabs' tools"
        );
    }
    let Some(path) = fuxx_base::paths::home().map(|home| fuxx_wire::scripting::socket_path(&home))
    else {
        eprintln!("[fuxx] scripting: $HOME is unset; running without it");
        return None;
    };
    let (guard, requests) = match api_server::start(&path) {
        Ok(started) => started,
        Err(e) => {
            eprintln!("[fuxx] scripting: {e}; running without it");
            return None;
        }
    };
    eprintln!("[fuxx] scripting: listening on {}", path.display());
    cx.set_global(Scripting { _guard: guard });
    // GPUI doesn't drop globals on quit; take the guard so the socket file goes away.
    cx.on_app_quit(|cx| {
        drop(cx.remove_global::<Scripting>());
        async {}
    })
    .detach();
    Some((path, requests))
}

/// The repo's root (two folders above this crate's), for the tests and the screenshot runner:
/// `target/ui-shots`, `tests/ui-shots-ref`, `assets/`, `examples/` live there, not in the crate.
#[cfg(any(test, feature = "ui-shots"))]
pub(crate) fn repo_root() -> &'static std::path::Path {
    static ROOT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        root.canonicalize().unwrap_or(root)
    })
}

fn main() {
    pty::set_temp_root(temp_files::root);
    // `fuxx <command>` talks to the running app and exits; only no command opens the window.
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Dev-only (`ui-shots` feature): render the UI scenes off-screen and check them (PNGs only
    // with `--png`), then exit.
    #[cfg(feature = "ui-shots")]
    if args.first().map(String::as_str) == Some("__ui-shots") {
        ui_shots::run(&args[1..]);
    }
    let caller = std::env::var("FUXX_SESSION")
        .ok()
        .and_then(|s| s.strip_prefix('s')?.parse().ok());
    // An agent tab's process (`FUXX_AGENT_TAB`): its `fuxx link open` opens beside that tab.
    let agent = std::env::var(open_shims::AGENT_VAR).ok();
    match cli::parse(&args, caller).map(|c| cli::with_agent(c, agent.as_deref())) {
        Ok(Cli::Gui) => {}
        Ok(Cli::Help(usage)) => {
            print!("{usage}");
            std::process::exit(0);
        }
        Ok(Cli::BrowserProbe) => fuxx_browser_ui::window::probe::run_probe(),
        #[cfg(debug_assertions)]
        Ok(Cli::PaneBrowserProbe) => browser_host::probe::run_probe(),
        #[cfg(debug_assertions)]
        Ok(Cli::ChromiumProbe) => browser_host::probe::chromium::run_probe(),
        #[cfg(not(debug_assertions))]
        Ok(Cli::PaneBrowserProbe | Cli::ChromiumProbe) => {
            eprintln!("fuxx: this self-test is only in a debug build");
            std::process::exit(2);
        }
        Ok(Cli::Mcp) => std::process::exit(mcp::run(client_socket(), caller)),
        Ok(Cli::TabTools) => std::process::exit(tab_tools::run()),
        Ok(Cli::Daemon(command)) => std::process::exit(run_daemon(command)),
        Ok(Cli::Call {
            command,
            request,
            json,
            stream,
        }) => std::process::exit(run_command(command, request, json, stream)),
        // Already worded `fuxx <command>: …`.
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    }

    // From the app bundle with no terminal, the window's output goes to fuxx.log. Only here: not
    // for `fuxx <command>` or the daemon, which returned above.
    if let Some(home) = fuxx_base::paths::home() {
        app_log::start(&home);
    }
    // Before any terminal starts (M11l): the zsh integration's scripts, written only when
    // missing or changed. A failure is logged and leaves it off.
    shell_integration::setup();
    // And the auto-open shims (`open`, `xdg-open`, `$BROWSER`), written only when changed.
    open_shims::setup();
    // Clicks on fuxx's banners, heard from before the app runs (a click that opened fuxx comes
    // as it starts), wait here for the workspace (from the app bundle only).
    let (clicked, clicks) = futures::channel::mpsc::unbounded();
    native_notify::install(move |terminal| {
        let _ = clicked.unbounded_send(terminal);
    });

    // macOS apps normally keep running with no windows; a terminal should quit instead.
    application()
        .with_assets(fuxx_ui::icons::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            cx.bind_keys(new_bindings());
            cx.bind_keys(key_bindings());
            // Read once, before any view exists: every view takes its theme and font from it, the
            // agent submenu is built from its presets, and `persistent-sessions` decides who
            // runs the sessions.
            settings_file::load(cx);
            // The edit ledger (M11af): agents' file edits and working spans.
            edit_ledger_global::init(cx);
            // The agents' reasons under changed lines (M11ag): filed as edits finish.
            cx.set_global(edit_notes::NoteStore::default());
            // What each agent can say about itself (M11ak): its models, commands and usage.
            cx.set_global(agent_catalog::Catalogs::default());
            // A `cargo run` build has no app package to take its Dock icon from.
            app_icon::show_in_dock();
            // Motion follows the `animations` setting and macOS Reduce motion from here on.
            reduce_motion::watch(cx);
            // Chore 55: from the app bundle, a stall of the main thread is written to fuxx.log
            // with a sample of where it is (`stall_watch`).
            if native_notify::is_bundled()
                && let Some(home) = fuxx_base::paths::home()
            {
                let start = std::time::Instant::now();
                stall_watch::start(start, daemon::logs_dir(&home));
                cx.spawn(async move |cx| {
                    loop {
                        cx.background_executor().timer(stall_watch::BEAT).await;
                        stall_watch::beat(start);
                    }
                })
                .detach();
            }
            let persistent = cx.global::<SessionSettings>().persistent;
            if persistent {
                cx.bind_keys(persistent_bindings());
            }
            cx.on_action(|_: &OpenPreferences, cx: &mut App| preferences::open_or_activate(cx));
            cx.on_action(|_: &Bigger, cx: &mut App| {
                preferences::step_font_size(cx, FontStep::Bigger)
            });
            cx.on_action(|_: &Smaller, cx: &mut App| {
                preferences::step_font_size(cx, FontStep::Smaller)
            });
            cx.on_action(|_: &ActualSize, cx: &mut App| {
                preferences::step_font_size(cx, FontStep::ActualSize)
            });
            cx.on_action(|_: &Hide, cx: &mut App| cx.hide());
            // Checks now, from any build; always answers in a sheet on the main window.
            cx.on_action(|_: &CheckForUpdates, cx: &mut App| updater::check(true, cx));
            // Before any window: the sidebar reads it.
            cx.set_global(updater::Updates {
                state: updater::UpdateState::Idle,
            });
            // The Help panels go to the main fuxx window whatever window is key; asked for again,
            // the shown page closes only if that window was key.
            cx.on_action(|_: &ShowShortcuts, cx: &mut App| {
                with_help_window(cx, |workspace, was_key, window, cx| {
                    workspace.open_help(HelpPage::Shortcuts, was_key, window, cx)
                })
            });
            cx.on_action(|_: &ShowCommands, cx: &mut App| {
                with_help_window(cx, |workspace, was_key, window, cx| {
                    workspace.open_help(HelpPage::Commands, was_key, window, cx)
                })
            });
            // Read off the UI thread (it waits up to 2 s for macOS), then asked on the main
            // window in a sheet.
            cx.on_action(|_: &ShowNotificationStatus, cx: &mut App| {
                let read = cx
                    .background_executor()
                    .spawn(async { (native_notify::is_bundled(), native_notify::permission()) });
                cx.spawn(async move |cx| {
                    let (bundled, permission) = read.await;
                    cx.update(|cx| show_notification_status(bundled, permission, cx));
                })
                .detach();
            });
            // Neither needs a window. The macOS version is read off the UI thread.
            cx.on_action(|_: &ReportIssue, cx: &mut App| {
                let read = cx
                    .background_executor()
                    .spawn(async { fuxx_base::os::macos_version() });
                cx.spawn(async move |cx| {
                    let os = read.await;
                    cx.update(|cx| {
                        cx.open_url(&help_menu::issue_url(
                            env!("CARGO_PKG_VERSION"),
                            os.as_deref(),
                        ))
                    });
                })
                .detach();
            });
            cx.on_action(|_: &ShowLogs, cx: &mut App| {
                if let Some(home) = fuxx_base::paths::home() {
                    let dir = daemon::logs_dir(&home);
                    if std::fs::create_dir_all(&dir).is_ok() {
                        cx.open_with_system(&dir);
                    }
                }
            });
            cx.on_action(|_: &ShowWelcome, cx: &mut App| {
                with_help_window(cx, |workspace, _, window, cx| {
                    workspace.open_welcome(welcome_items::Origin::Help, window, cx)
                })
            });
            cx.on_action(|_: &ShowWelcomeTips, cx: &mut App| {
                with_help_window(cx, |workspace, _, window, cx| {
                    workspace.show_welcome_tips(window, cx)
                })
            });
            cx.on_action(|_: &Minimize, cx: &mut App| {
                with_key_window(cx, |window| window.minimize_window())
            });
            cx.on_action(|_: &Zoom, cx: &mut App| {
                with_key_window(cx, |window| window.zoom_window())
            });
            let scripting = start_scripting(cx);
            set_menus(cx, persistent.then_some(0));

            // Before the window: opening it restores terminals, and each reads the plugins global
            // to decide whether its shell loads helper plugins. Set later, launch terminals would
            // start without them. (`Appearance`, which it needs, is set above.)
            plugins::init(cx);
            // After the plugins, and before a tab is restored: which engine its page is on.
            browser_host::engine::start(cx);
            accounts::init(cx);
            // Before it too: the first agent tab's models are told from the ones seen before.
            agent_updates::init(cx);
            let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
            let windows_before = reduce_motion::window_numbers();
            let (light_x, light_y) = TRAFFIC_LIGHTS;
            let main_window = cx
                .open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        // Integrated: no system titlebar; the traffic lights sit in the window's
                        // top band, which fuxx draws and moves the window by (see `Workspace`).
                        titlebar: Some(TitlebarOptions {
                            title: Some("fuxx".into()),
                            appears_transparent: true,
                            traffic_light_position: Some(point(px(light_x), px(light_y))),
                        }),
                        app_owns_titlebar_drag: true,
                        ..Default::default()
                    },
                    move |window, cx| {
                        cx.new(|cx| Workspace::new(scripting, clicks, persistent, window, cx))
                    },
                )
                .expect("failed to open the window");
            // The marks stop animating while this window can't be seen.
            reduce_motion::watch_window(&windows_before, cx);
            // Browser tabs' pages go in this window, over GPUI's view.
            match fuxx_browser_ui::webkit::NativeWindow::find(&windows_before) {
                Some(native) => cx.set_global(native),
                None => eprintln!(
                    "[fuxx] browser: the main window wasn't found; browser tabs show no page"
                ),
            }
            // With persistence on, quitting (here, or by closing the window) only detaches: the
            // background service keeps the sessions running. Not while a quit that ends
            // sessions first is under way: that one finishes.
            cx.on_action(move |_: &Quit, cx: &mut App| {
                if main_window
                    .read(cx)
                    .is_ok_and(|workspace| workspace.quitting)
                {
                    eprintln!("[fuxx] already quitting: waiting for the sessions to end");
                } else {
                    cx.quit();
                }
            });
            // Ends every session (the background service's too), then quits.
            cx.on_action(move |_: &QuitAndEndSessions, cx: &mut App| {
                let ended =
                    main_window.update(cx, |workspace, _, cx| workspace.end_all_and_quit(cx));
                if ended.is_err() {
                    cx.quit();
                }
            });
            // The terminal window is the app: closing it quits, even with Preferences still open
            // (quitting on the last window closed alone would keep fuxx running then).
            let main_id = main_window.window_id();
            cx.on_window_closed(move |cx, id| {
                if id == main_id {
                    cx.quit();
                }
            })
            .detach();
            // A bundled fuxx asks GitHub for a newer release 10 s from now, then daily.
            updater::start_schedule(cx);
            // A bundled fuxx records the days it is open and sends them on the same timing (M11bg).
            usage_ping::start(cx);
            // A bundled fuxx looks for newer agents 30 s from now, then daily (M11bk).
            agent_updates::start(cx);
            // A bundled fuxx reaches the agent tabs you turned remote from Telegram (M11bh).
            flying_fuxx::start(cx);
            // Only now that the window has opened does an updated fuxx delete the app its
            // update replaced (`fuxx.app.previous`), so a release that crashes opening its
            // window leaves the old copy to open by hand. Its own thread, so a big folder
            // doesn't hold up the window. From the app bundle only, never `cargo run`.
            if native_notify::is_bundled()
                && let Some(app) = std::env::current_exe()
                    .ok()
                    .and_then(|exe| updater::self_update_target(&exe, |_| true))
            {
                std::thread::spawn(move || updater::clean_previous(&app));
            }
            // Pasted images written for agy (a day old or more) go, off the UI thread.
            std::thread::spawn(agent_tab::clean_old_pasted);
            // Closed tabs' temp folders past the setting go, now and every hour (off the UI
            // thread; the temp-files chore).
            temp_files::start_sweeping(cx);
            // The sessions fuxx's agent tabs started (M11az).
            agent_sessions::init(cx);
            agent_sessions::start_sweeping(cx);
            // The agent boxes' prompt history, read (and compacted) off the UI thread.
            prompt_history::PromptHistory::load(cx);
            cx.activate(true);
        });
}

/// The fuxx menu's Quit item: with persistence on, how many sessions keep running after it.
fn quit_title(keep_running: usize) -> String {
    match keep_running {
        0 => "Quit fuxx".into(),
        1 => "Quit fuxx (1 session keeps running)".into(),
        n => format!("Quit fuxx ({n} sessions keep running)"),
    }
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
