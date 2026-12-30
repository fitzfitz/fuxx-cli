use gpui::{MenuItem, OsAction};

use super::{
    ActualSize, Bigger, CheckForUpdates, ReportIssue, ShowCommands, ShowLogs,
    ShowNotificationStatus, ShowShortcuts, ShowWelcome, ShowWelcomeTips, Smaller, app_items,
    edit_menu, file_menu, key_bindings, menu_bar, new_bindings, new_items, quit_title, view_menu,
    window_menu,
};
use crate::workspace::{
    CloseSession, EqualizePanes, NewTab, NewTabInWorkspaceFolder, NewWorkspace, NextNeedingYou,
    NextPane, NextTab, OpenPalette, OpenSwitcher, PrevPane, PrevTab, RenameSession, SelectSession1,
    SelectSession9, SplitDown, SplitRight, ToggleRightSidebar, ToggleSidebar,
};
use fuxx_browser_ui::tab::{GoBack, GoForward, Reload, ResetZoom, ZoomIn, ZoomOut};
use fuxx_terminal_ui::actions::Paste;
use fuxx_workspace::actions::Copy;
use gpui::{Action, KeyBinding, KeyContext, Keymap, Keystroke};

#[test]
fn the_edit_menu_hands_its_items_to_the_os() {
    let menu = edit_menu();
    assert_eq!(menu.name.as_ref(), "Edit");
    let items: Vec<_> = menu
        .items
        .iter()
        .map(|item| match item {
            MenuItem::Action {
                name,
                action,
                os_action,
                ..
            } => (name.to_string(), action.boxed_clone(), *os_action),
            _ => panic!("only actions"),
        })
        .collect();
    let names: Vec<&str> = items.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(names, ["Cut", "Copy", "Paste", "Select All"]);
    let os: Vec<Option<OsAction>> = items.iter().map(|(_, _, o)| *o).collect();
    assert!(
        os == [
            Some(OsAction::Cut),
            Some(OsAction::Copy),
            Some(OsAction::Paste),
            Some(OsAction::SelectAll)
        ]
    );
    // The terminal's own ⌘C and ⌘V stay what they were.
    assert!(items[1].1.partial_eq(&Copy));
    assert!(items[2].1.partial_eq(&Paste));
}

/// Each item's name.
fn names(menu: &gpui::Menu) -> Vec<String> {
    menu.items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action { name, .. } => Some(name.to_string()),
            _ => None,
        })
        .collect()
}

/// Each item's name, "\u{2014}" for a separator.
fn names_and_separators(items: &[MenuItem]) -> Vec<String> {
    items
        .iter()
        .map(|item| match item {
            MenuItem::Action { name, .. } => name.to_string(),
            MenuItem::Separator => "\u{2014}".to_string(),
            _ => panic!("only actions and separators"),
        })
        .collect()
}

#[test]
fn the_fuxx_menu_checks_for_updates_above_hide() {
    let sep = "\u{2014}";
    assert_eq!(
        names_and_separators(&app_items(None)),
        [
            "Check for Updates\u{2026}",
            sep,
            "Hide fuxx",
            sep,
            "Quit fuxx"
        ]
    );
    assert_eq!(
        names_and_separators(&app_items(Some(2))),
        [
            "Check for Updates\u{2026}",
            sep,
            "Hide fuxx",
            sep,
            "Quit fuxx (2 sessions keep running)",
            "Quit fuxx and End All Sessions"
        ]
    );
    let MenuItem::Action { action, .. } = &app_items(None)[0] else {
        panic!("an action first");
    };
    assert!(action.partial_eq(&CheckForUpdates));
}

#[test]
fn the_view_and_window_menus() {
    assert_eq!(
        names(&view_menu()),
        [
            "Toggle Sidebar",
            "Toggle Right Sidebar",
            "Bigger",
            "Smaller",
            "Actual Size"
        ]
    );
    assert_eq!(names(&window_menu()), ["Minimize", "Zoom"]);
}

#[test]
fn the_help_menu_comes_last_with_its_ten_items() {
    let bar = menu_bar(vec![], vec![]);
    let menus: Vec<&str> = bar.iter().map(|m| m.name.as_ref()).collect();
    assert_eq!(
        menus,
        ["fuxx", "File", "Edit", "Pane", "View", "Window", "Help"]
    );
    let help = crate::help_menu::menu();
    assert_eq!(help.name.as_ref(), "Help");
    // Each item's name and action ("—" for a separator).
    let actions: [Box<dyn Action>; 7] = [
        Box::new(ShowShortcuts),
        Box::new(ShowCommands),
        Box::new(ShowNotificationStatus),
        Box::new(ShowWelcomeTips),
        Box::new(ReportIssue),
        Box::new(ShowLogs),
        Box::new(ShowWelcome),
    ];
    let items: Vec<(String, Option<usize>)> = help
        .items
        .iter()
        .map(|item| match item {
            MenuItem::Action { name, action, .. } => (
                name.to_string(),
                actions.iter().position(|a| action.partial_eq(&**a)),
            ),
            MenuItem::Separator => ("\u{2014}".to_string(), None),
            _ => panic!("only actions and separators"),
        })
        .collect();
    let want: Vec<(String, Option<usize>)> = [
        ("Welcome to fuxx", Some(6)),
        ("\u{2014}", None),
        ("Keyboard Shortcuts", Some(0)),
        ("fuxx Command Reference", Some(1)),
        ("\u{2014}", None),
        ("Notifications Status\u{2026}", Some(2)),
        ("Show Tips Card", Some(3)),
        ("\u{2014}", None),
        ("Report an Issue\u{2026}", Some(4)),
        ("Show Logs", Some(5)),
    ]
    .into_iter()
    .map(|(name, at)| (name.to_string(), at))
    .collect();
    assert_eq!(items, want);
}

#[test]
fn up_and_down_scroll_the_help_panel_from_its_box() {
    let keymap = keymap();
    let stack = &["Workspace", "HelpPanel", "NameInput"][..];
    let up = runs(&keymap, "up", stack);
    assert!(
        up.partial_eq(&crate::help_panel::ScrollUp),
        "up: {}",
        up.name()
    );
    let down = runs(&keymap, "down", stack);
    assert!(
        down.partial_eq(&crate::help_panel::ScrollDown),
        "down: {}",
        down.name()
    );
}

#[test]
fn command_slash_shows_the_shortcuts_wherever_the_focus_is() {
    let keymap = keymap();
    for stack in [
        TERMINAL,
        RENAME_BOX,
        WORKSPACE,
        PAGE,
        ADDRESS_FIELD,
        &["Workspace", "HelpPanel", "NameInput"][..],
    ] {
        let got = runs(&keymap, "cmd-/", stack);
        assert!(
            got.partial_eq(&ShowShortcuts),
            "cmd-/ in {stack:?}: {}",
            got.name()
        );
    }
}

/// ⌘Z / ⇧⌘Z undo and redo in every text field (the 2026-11-24 chores): the agent box and
/// every one-line field; the Files tree's own ⌘Z (Put Back) stays outside a field.
#[test]
fn cmd_z_undoes_in_every_text_field() {
    let keymap = keymap();
    let composer: &[&str] = &["Workspace", "AgentTab", "Composer"];
    let field: &[&str] = &["Workspace", "Palette", "NameInput"];
    let tree_field: &[&str] = &["Workspace", "FileTree", "NameInput"];
    assert!(runs(&keymap, "cmd-z", composer).partial_eq(&crate::composer::Undo));
    assert!(runs(&keymap, "cmd-shift-z", composer).partial_eq(&crate::composer::Redo));
    assert!(runs(&keymap, "cmd-z", field).partial_eq(&fuxx_ui::components::name_input::Undo));
    assert!(runs(&keymap, "cmd-shift-z", field).partial_eq(&fuxx_ui::components::name_input::Redo));
    assert!(runs(&keymap, "cmd-z", tree_field).partial_eq(&fuxx_ui::components::name_input::Undo));
}

#[test]
fn command_t_is_a_new_tab_and_command_n_a_new_workspace() {
    let bindings = new_bindings();
    let of = |keys: &str| {
        let typed = [Keystroke::parse(keys).unwrap()];
        let hits: Vec<_> = bindings
            .iter()
            .filter(|b| b.match_keystrokes(&typed) == Some(false))
            .collect();
        assert_eq!(hits.len(), 1, "{keys}");
        hits[0].action().boxed_clone()
    };
    assert!(of("cmd-t").partial_eq(&NewTab));
    assert!(of("cmd-n").partial_eq(&NewWorkspace));
    // A fresh tab in the workspace's folder, not the current terminal's.
    assert!(of("cmd-shift-t").partial_eq(&NewTabInWorkspaceFolder));
}

/// fuxx's keymap, bound as `main` binds it.
fn keymap() -> Keymap {
    let mut bindings = new_bindings().to_vec();
    bindings.extend(key_bindings());
    Keymap::new(bindings)
}

/// The action GPUI runs for `keys` when what has the focus sits in key contexts `stack`
/// (outermost first): the first binding it finds (each one found is handled where these
/// keys go, so the first is the one that runs).
fn runs(keymap: &Keymap, keys: &str, stack: &[&str]) -> Box<dyn Action> {
    let contexts: Vec<KeyContext> = stack
        .iter()
        .map(|c| KeyContext::parse(c).unwrap())
        .collect();
    let (found, _) = keymap.bindings_for_input(&[Keystroke::parse(keys).unwrap()], &contexts);
    found
        .first()
        .unwrap_or_else(|| panic!("{keys} in {stack:?}: nothing bound"))
        .action()
        .boxed_clone()
}

/// Where the focus can be: a browser tab (its page has the keyboard, or the tab itself), its
/// address field, a terminal, the sidebar's rename box, and none of those.
const PAGE: &[&str] = &["Workspace", "BrowserTab"];
const ADDRESS_FIELD: &[&str] = &["Workspace", "BrowserTab", "AddressField", "NameInput"];
const TERMINAL: &[&str] = &["Workspace", "Terminal"];
const RENAME_BOX: &[&str] = &["Workspace", "NameInput"];
const WORKSPACE: &[&str] = &["Workspace"];

/// A key, what it does in a browser tab, and what it does elsewhere.
type KeyCase = (&'static str, Box<dyn Action>, Box<dyn Action>);

#[test]
fn browser_keys_act_on_the_page_only_while_a_browser_tab_has_the_focus() {
    let keymap = keymap();
    let keys: [KeyCase; 7] = [
        ("cmd-r", Box::new(Reload), Box::new(RenameSession)),
        ("cmd-[", Box::new(GoBack), Box::new(PrevPane)),
        ("cmd-]", Box::new(GoForward), Box::new(NextPane)),
        ("cmd-=", Box::new(ZoomIn), Box::new(Bigger)),
        ("cmd-+", Box::new(ZoomIn), Box::new(Bigger)),
        ("cmd--", Box::new(ZoomOut), Box::new(Smaller)),
        ("cmd-0", Box::new(ResetZoom), Box::new(ActualSize)),
    ];
    for (key, page, fuxx) in keys {
        for stack in [PAGE, ADDRESS_FIELD] {
            let got = runs(&keymap, key, stack);
            assert!(got.partial_eq(&*page), "{key} in {stack:?}: {}", got.name());
        }
        for stack in [TERMINAL, RENAME_BOX, WORKSPACE] {
            let got = runs(&keymap, key, stack);
            assert!(got.partial_eq(&*fuxx), "{key} in {stack:?}: {}", got.name());
        }
    }
}

#[test]
fn fuxx_keys_still_reach_fuxx_from_a_browser_tab() {
    let keymap = keymap();
    let keys: [(&str, Box<dyn Action>); 12] = [
        ("cmd-w", Box::new(CloseSession)),
        ("cmd-t", Box::new(NewTab)),
        ("cmd-n", Box::new(NewWorkspace)),
        ("cmd-d", Box::new(SplitRight)),
        ("cmd-shift-d", Box::new(SplitDown)),
        ("cmd-1", Box::new(SelectSession1)),
        ("cmd-9", Box::new(SelectSession9)),
        ("cmd-p", Box::new(OpenSwitcher)),
        ("cmd-k", Box::new(OpenPalette)),
        ("cmd-shift-u", Box::new(NextNeedingYou)),
        ("ctrl-cmd-=", Box::new(EqualizePanes)),
        ("ctrl-tab", Box::new(NextTab)),
    ];
    for (key, fuxx) in keys {
        for stack in [PAGE, ADDRESS_FIELD] {
            let got = runs(&keymap, key, stack);
            assert!(got.partial_eq(&*fuxx), "{key} in {stack:?}: {}", got.name());
        }
    }
    assert!(runs(&keymap, "ctrl-shift-tab", PAGE).partial_eq(&PrevTab));
    // And from a file tab (its own key context), ⌘K and ⌘P still open the palette.
    let file_tab: &[&str] = &["Workspace", "FileTab"];
    assert!(runs(&keymap, "cmd-k", file_tab).partial_eq(&OpenPalette));
    assert!(runs(&keymap, "cmd-p", file_tab).partial_eq(&OpenSwitcher));
}

#[test]
fn shift_command_arrows_jump_between_commands_in_a_terminal() {
    use fuxx_terminal_ui::actions::{
        CopyCommandOutput, NextCommand, PrevCommand, ScrollPageDown, ScrollPageUp,
    };
    let keymap = keymap();
    let keys: [(&str, Box<dyn Action>); 5] = [
        ("cmd-shift-up", Box::new(PrevCommand)),
        ("cmd-shift-down", Box::new(NextCommand)),
        ("cmd-shift-c", Box::new(CopyCommandOutput)),
        // ⌘↑ / ⌘↓ stay page scroll.
        ("cmd-up", Box::new(ScrollPageUp)),
        ("cmd-down", Box::new(ScrollPageDown)),
    ];
    for (key, action) in keys {
        let got = runs(&keymap, key, TERMINAL);
        assert!(got.partial_eq(&*action), "{key}: {}", got.name());
    }
    // Only in a terminal: elsewhere ⇧⌘C is nothing of the terminal's.
    let file_tab: &[&str] = &["Workspace", "FileTab"];
    for stack in [file_tab, PAGE, WORKSPACE] {
        for key in ["cmd-shift-up", "cmd-shift-down", "cmd-shift-c"] {
            let contexts: Vec<KeyContext> = stack
                .iter()
                .map(|c| KeyContext::parse(c).unwrap())
                .collect();
            let got = keymap.bindings_for_input(&[Keystroke::parse(key).unwrap()], &contexts);
            assert!(
                got.0
                    .iter()
                    .all(|b| !b.action().name().starts_with("terminal::")),
                "{key} in {stack:?}"
            );
        }
    }
}

/// The agent tab's composer: its own keys, the `@` list's ↑/↓ while it is open, and
/// fuxx's keys still reaching fuxx.
#[test]
fn composer_keys_stay_in_the_composer() {
    use crate::composer;
    let keymap = keymap();
    let composer: &[&str] = &["Workspace", "AgentTab", "Composer"];
    let at_list: &[&str] = &["Workspace", "AgentTab", "AtPopup", "Composer"];
    let keys: [(&str, Box<dyn Action>); 9] = [
        ("enter", Box::new(composer::Send)),
        ("shift-enter", Box::new(composer::Newline)),
        ("escape", Box::new(composer::Stop)),
        ("up", Box::new(crate::agent_tab::HistoryUp)),
        ("down", Box::new(crate::agent_tab::HistoryDown)),
        ("cmd-left", Box::new(composer::LineStart)),
        ("cmd-v", Box::new(composer::Paste)),
        ("cmd-c", Box::new(composer::Copy)),
        ("cmd-a", Box::new(composer::SelectAll)),
    ];
    for (key, action) in keys {
        let got = runs(&keymap, key, composer);
        assert!(got.partial_eq(&*action), "{key}: {}", got.name());
    }
    assert!(runs(&keymap, "up", at_list).partial_eq(&crate::agent_tab::AtUp));
    assert!(runs(&keymap, "down", at_list).partial_eq(&crate::agent_tab::AtDown));
    assert!(runs(&keymap, "tab", at_list).partial_eq(&composer::Complete));
    // Enter and Esc stay the composer's: the tab picks the file / closes the list.
    assert!(runs(&keymap, "enter", at_list).partial_eq(&composer::Send));
    assert!(runs(&keymap, "escape", at_list).partial_eq(&composer::Stop));
    // fuxx's own keys still work from the composer.
    assert!(runs(&keymap, "cmd-k", composer).partial_eq(&OpenPalette));
    assert!(runs(&keymap, "cmd-t", composer).partial_eq(&NewTab));
    assert!(runs(&keymap, "cmd-w", composer).partial_eq(&CloseSession));
}

/// Prompt suggestions and history (chores after M11ar): in the agent tab's box, Tab takes
/// the suggestion and ↑/↓ (⌃P/⌃N) recall prompts, each falling back to the composer's own
/// key when it doesn't apply; the `@` and `/` lists still win while open.
#[test]
fn tab_takes_the_suggestion_and_arrows_recall_prompts() {
    use crate::agent_tab::{AtDown, AtUp, HistoryDown, HistoryUp};
    use crate::composer;
    let keymap = keymap();
    let composer: &[&str] = &["Workspace", "AgentTab", "Composer"];
    let at_list: &[&str] = &["Workspace", "AgentTab", "AtPopup", "Composer"];
    let found = |keys: &str, stack: &[&str]| -> Vec<Box<dyn Action>> {
        let contexts: Vec<KeyContext> = stack
            .iter()
            .map(|c| KeyContext::parse(c).unwrap())
            .collect();
        let typed = [Keystroke::parse(keys).unwrap()];
        let (found, _) = keymap.bindings_for_input(&typed, &contexts);
        found.iter().map(|b| b.action().boxed_clone()).collect()
    };
    let tab = found("tab", composer);
    assert!(tab[0].partial_eq(&composer::TakeSuggestion));
    for (keys, history, caret) in [
        (
            "up",
            &HistoryUp as &dyn Action,
            &composer::MoveUp as &dyn Action,
        ),
        ("down", &HistoryDown, &composer::MoveDown),
        ("ctrl-p", &HistoryUp, &composer::MoveUp),
        ("ctrl-n", &HistoryDown, &composer::MoveDown),
    ] {
        let got = found(keys, composer);
        assert!(got[0].partial_eq(history), "{keys}: {}", got[0].name());
        // When it doesn't recall, the key moves the caret as before.
        assert!(got[1].partial_eq(caret), "{keys}: then {}", got[1].name());
    }
    // The lists over the box keep their keys (Tab completes, ↑/↓ move the list).
    let tab = found("tab", at_list);
    assert!(tab[0].partial_eq(&composer::Complete), "{}", tab[0].name());
    assert!(found("up", at_list)[0].partial_eq(&AtUp));
    assert!(found("down", at_list)[0].partial_eq(&AtDown));
    assert!(found("ctrl-p", at_list)[0].partial_eq(&AtUp));
    // A terminal's or another box's Tab and arrows are untouched.
    assert!(runs(&keymap, "shift-tab", composer).partial_eq(&crate::agent_tab::CycleMode));
    let other_box: &[&str] = &["Workspace", "Composer"];
    assert!(runs(&keymap, "up", other_box).partial_eq(&composer::MoveUp));
}

/// The subagent pills (M11ar): ⌥⌘[ / ⌥⌘] step between Main and the lanes in an agent tab.
#[test]
fn the_lane_keys_are_bound_in_the_agent_tab() {
    let keymap = keymap();
    let tab: &[&str] = &["Workspace", "AgentTab"];
    assert!(runs(&keymap, "alt-cmd-[", tab).partial_eq(&crate::agent_tab::PrevLane));
    assert!(runs(&keymap, "alt-cmd-]", tab).partial_eq(&crate::agent_tab::NextLane));
}

/// ⇧Tab moves an agent tab to its next mode, from the message box too (a chore after
/// M11ar).
#[test]
fn shift_tab_cycles_the_agent_mode() {
    let keymap = keymap();
    let tab: &[&str] = &["Workspace", "AgentTab"];
    let composer: &[&str] = &["Workspace", "AgentTab", "Composer"];
    assert!(runs(&keymap, "shift-tab", tab).partial_eq(&crate::agent_tab::CycleMode));
    assert!(runs(&keymap, "shift-tab", composer).partial_eq(&crate::agent_tab::CycleMode));
}

/// The rewind pick (batch 3, chore 2: Esc Esc in the empty box): ↑/↓ move between your
/// messages, ↩ rewinds, ⌘↩ forks, ⌘C copies, Esc leaves; the box's own keys otherwise.
#[test]
fn the_rewind_pick_keys_win_in_the_box_while_picking() {
    use crate::agent_tab::{PickCopy, PickDown, PickFork, PickLeave, PickRewind, PickUp};
    let keymap = keymap();
    let pick: &[&str] = &["Workspace", "AgentTab RewindPick", "Composer"];
    let keys: [(&str, Box<dyn Action>); 6] = [
        ("up", Box::new(PickUp)),
        ("down", Box::new(PickDown)),
        ("enter", Box::new(PickRewind)),
        ("cmd-enter", Box::new(PickFork)),
        ("cmd-c", Box::new(PickCopy)),
        ("escape", Box::new(PickLeave)),
    ];
    for (key, action) in keys {
        let got = runs(&keymap, key, pick);
        assert!(got.partial_eq(&*action), "{key}: {}", got.name());
    }
    let composer: &[&str] = &["Workspace", "AgentTab", "Composer"];
    assert!(runs(&keymap, "escape", composer).partial_eq(&crate::composer::Stop));
    assert!(runs(&keymap, "enter", composer).partial_eq(&crate::composer::Send));
}

/// Batch 3, chore 8: while the question card has the keys (the box empty), ↑/↓ move, ←/→
/// change question, Space checks, ↩ picks, Tab goes to the box, Esc skips and 1–9 pick;
/// a letter stays the box's. Without it, the box's own keys.
#[test]
fn the_question_card_keys_win_in_the_empty_box() {
    use crate::agent_tab::{
        AskDown, AskEnter, AskNext, AskPick1, AskPick9, AskPrev, AskSkip, AskSpace, AskToBox, AskUp,
    };
    let keymap = keymap();
    let ask: &[&str] = &["Workspace", "AgentTab AgentAsk", "Composer"];
    let keys: [(&str, Box<dyn Action>); 10] = [
        ("up", Box::new(AskUp)),
        ("down", Box::new(AskDown)),
        ("left", Box::new(AskPrev)),
        ("right", Box::new(AskNext)),
        ("space", Box::new(AskSpace)),
        ("enter", Box::new(AskEnter)),
        ("tab", Box::new(AskToBox)),
        ("escape", Box::new(AskSkip)),
        ("1", Box::new(AskPick1)),
        ("9", Box::new(AskPick9)),
    ];
    for (key, action) in keys {
        let got = runs(&keymap, key, ask);
        assert!(got.partial_eq(&*action), "{key}: {}", got.name());
    }
    let contexts: Vec<KeyContext> = ask.iter().map(|c| KeyContext::parse(c).unwrap()).collect();
    let (found, _) = keymap.bindings_for_input(&[Keystroke::parse("a").unwrap()], &contexts);
    assert!(found.is_empty(), "a letter is the box's");
    let composer: &[&str] = &["Workspace", "AgentTab", "Composer"];
    assert!(runs(&keymap, "escape", composer).partial_eq(&crate::composer::Stop));
    assert!(runs(&keymap, "enter", composer).partial_eq(&crate::composer::Send));
    assert!(
        runs(&keymap, "up", composer).partial_eq(&crate::agent_tab::HistoryUp),
        "↑ in the box: its own (it goes back to the card from there)"
    );
}

/// The tool modal (chores after M11ab, spec A §B): Esc goes back or closes it and never
/// stops the agent; ↑/↓ walk the tools, not the composer's history; fuxx's keys still work.
#[test]
fn the_tool_modal_keys_stay_in_the_modal() {
    let keymap = keymap();
    let modal: &[&str] = &["Workspace", "AgentTab", "AgentToolModal"];
    assert!(runs(&keymap, "escape", modal).partial_eq(&crate::agent_tab::ModalBack));
    assert!(runs(&keymap, "up", modal).partial_eq(&crate::agent_tab::ModalPrev));
    assert!(runs(&keymap, "down", modal).partial_eq(&crate::agent_tab::ModalNext));
    let image: &[&str] = &["Workspace", "AgentTab", "AgentImageView"];
    assert!(
        runs(&keymap, "escape", image).partial_eq(&crate::agent_tab::CloseImage),
        "Esc closes the image viewer, never stops the agent"
    );
    assert!(runs(&keymap, "cmd-k", modal).partial_eq(&OpenPalette));
    assert!(runs(&keymap, "cmd-t", modal).partial_eq(&NewTab));
    assert!(runs(&keymap, "cmd-w", modal).partial_eq(&CloseSession));
}

/// A busy step's tracks (the agent activity chore): ←/→ move the column cursor, Enter opens
/// its call, Esc gives the keyboard back; fuxx's keys still work there.
#[test]
fn the_track_keys_stay_in_the_tracks() {
    let keymap = keymap();
    let tracks: &[&str] = &["Workspace", "AgentTab", "AgentTracks"];
    assert!(runs(&keymap, "left", tracks).partial_eq(&crate::agent_tab::TrackPrev));
    assert!(runs(&keymap, "right", tracks).partial_eq(&crate::agent_tab::TrackNext));
    assert!(runs(&keymap, "enter", tracks).partial_eq(&crate::agent_tab::TrackOpen));
    assert!(runs(&keymap, "escape", tracks).partial_eq(&crate::agent_tab::TrackLeave));
    // ⌥↑ in the box puts the keyboard on the latest busy step's tracks.
    let composer: &[&str] = &["Workspace", "AgentTab", "Composer"];
    assert!(runs(&keymap, "alt-up", composer).partial_eq(&crate::agent_tab::FocusTracks));
    assert!(runs(&keymap, "cmd-k", tracks).partial_eq(&OpenPalette));
    assert!(runs(&keymap, "cmd-w", tracks).partial_eq(&CloseSession));
}

/// The agent composer edits like the shell's line (zsh's emacs keys and the Mac ones the
/// terminal sends): ⌥⌫ and ⌃W a word back, ⌃U and ⌃K to the line's start and end, ⌃A/⌃E/
/// ⌃B/⌃F/⌃P/⌃N moves, ⌃H/⌃D a character; ⌃P/⌃N walk an open `@` list like ↑/↓.
#[test]
fn composer_edits_like_the_shell_line() {
    use crate::composer;
    let keymap = keymap();
    let composer: &[&str] = &["Workspace", "AgentTab", "Composer"];
    let at_list: &[&str] = &["Workspace", "AgentTab", "AtPopup", "Composer"];
    let keys: [(&str, Box<dyn Action>); 12] = [
        ("alt-backspace", Box::new(composer::DeleteWordLeft)),
        ("ctrl-w", Box::new(composer::DeleteWordLeft)),
        ("ctrl-u", Box::new(composer::Clear)),
        ("ctrl-k", Box::new(composer::DeleteToLineEnd)),
        ("ctrl-a", Box::new(composer::LineStart)),
        ("ctrl-e", Box::new(composer::LineEnd)),
        ("ctrl-b", Box::new(composer::MoveLeft)),
        ("ctrl-f", Box::new(composer::MoveRight)),
        // Prompt history first; it moves the caret when it doesn't recall.
        ("ctrl-p", Box::new(crate::agent_tab::HistoryUp)),
        ("ctrl-n", Box::new(crate::agent_tab::HistoryDown)),
        ("ctrl-h", Box::new(composer::Backspace)),
        ("ctrl-d", Box::new(composer::Delete)),
    ];
    for (key, action) in keys {
        let got = runs(&keymap, key, composer);
        assert!(got.partial_eq(&*action), "{key}: {}", got.name());
    }
    assert!(runs(&keymap, "ctrl-p", at_list).partial_eq(&crate::agent_tab::AtUp));
    assert!(runs(&keymap, "ctrl-n", at_list).partial_eq(&crate::agent_tab::AtDown));
}

/// The + menu's keys in its box: ↑↓ move the light; ←→ move it along the icon row only
/// while that row is lit, else they stay the caret's.
#[test]
fn the_context_menu_opens_from_the_keyboard_and_takes_its_arrows() {
    use crate::workspace_menu::{MenuChoose, MenuDismiss, MenuDown, MenuUp};
    use fuxx_workspace::actions::ShowMenu;
    let keymap = keymap();
    let file_tab: &[&str] = &["Workspace", "FileTab"];
    let tree: &[&str] = &["Workspace", "FileTree"];
    // Wave 3: the agent tab's box too.
    let agent_box: &[&str] = &["Workspace", "AgentTab", "Composer"];
    for stack in [TERMINAL, file_tab, tree, agent_box] {
        for key in ["shift-f10", super::MENU_KEY] {
            assert!(
                runs(&keymap, key, stack).partial_eq(&ShowMenu),
                "{key} in {stack:?}"
            );
        }
    }
    let menu: &[&str] = &["Workspace", "ContextMenu"];
    assert!(runs(&keymap, "up", menu).partial_eq(&MenuUp));
    assert!(runs(&keymap, "down", menu).partial_eq(&MenuDown));
    assert!(runs(&keymap, "enter", menu).partial_eq(&MenuChoose));
    assert!(runs(&keymap, "escape", menu).partial_eq(&MenuDismiss));
}

#[test]
fn the_files_menu_keys_work_in_the_tree_but_not_in_its_boxes() {
    use crate::files_panel::{CopyPath, CopyRelativePath, PutBack, TrashSelected};
    let keymap = keymap();
    let tree: &[&str] = &["Workspace", "FileTree"];
    let in_box: &[&str] = &["Workspace", "FileTree", "NameInput"];
    let keys: [(&str, Box<dyn Action>); 4] = [
        ("alt-cmd-c", Box::new(CopyPath)),
        ("alt-shift-cmd-c", Box::new(CopyRelativePath)),
        ("cmd-backspace", Box::new(TrashSelected)),
        ("cmd-z", Box::new(PutBack)),
    ];
    for (key, action) in keys {
        assert!(runs(&keymap, key, tree).partial_eq(&*action), "{key}");
    }
    // In the filter or Rename box, ⌘⌫ clears the box and ↩ confirms it.
    assert!(
        runs(&keymap, "cmd-backspace", in_box).partial_eq(&fuxx_ui::components::name_input::Clear)
    );
    assert!(runs(&keymap, "enter", in_box).partial_eq(&fuxx_ui::components::name_input::Confirm));
}

#[test]
fn the_new_tab_menus_keys_work_in_its_box() {
    use crate::new_tab::{IconNext, IconPrev, SelectNext, SelectPrev};
    let keymap = keymap();
    let on_row: &[&str] = &["Workspace", "NewTabMenu icons", "NameInput"];
    let off_row: &[&str] = &["Workspace", "NewTabMenu", "NameInput"];
    for stack in [on_row, off_row] {
        assert!(runs(&keymap, "up", stack).partial_eq(&SelectPrev));
        assert!(runs(&keymap, "down", stack).partial_eq(&SelectNext));
    }
    assert!(runs(&keymap, "left", on_row).partial_eq(&IconPrev));
    assert!(runs(&keymap, "right", on_row).partial_eq(&IconNext));
    assert!(runs(&keymap, "left", off_row).partial_eq(&fuxx_ui::components::name_input::MoveLeft));
    assert!(
        runs(&keymap, "right", off_row).partial_eq(&fuxx_ui::components::name_input::MoveRight)
    );
    assert!(runs(&keymap, "cmd-v", off_row).partial_eq(&fuxx_ui::components::name_input::Paste));
}

#[test]
fn command_v_pastes_into_the_palette_box() {
    let keymap = keymap();
    let palette_box: &[&str] = &["Workspace", "Palette", "NameInput"];
    let got = runs(&keymap, "cmd-v", palette_box);
    assert!(
        got.partial_eq(&fuxx_ui::components::name_input::Paste),
        "cmd-v in the palette's box: {}",
        got.name()
    );
    // A terminal's ⌘V is still the terminal's.
    assert!(runs(&keymap, "cmd-v", TERMINAL).partial_eq(&Paste));
}

/// Chore 53 (your report, 2026-12-01: "on the input field like copy, paste" in a file tab):
/// every text box takes ⌘C, ⌘X and ⌘V, wherever it sits: the file tab's find box (⌘C was
/// the file's copy, ⌘V nothing), the Files filter, a rename box, the folder picker.
#[test]
fn every_text_box_takes_copy_cut_and_paste() {
    use fuxx_ui::components::name_input;
    let keymap = keymap();
    let boxes: [&[&str]; 6] = [
        &["Workspace", "FileTab", "NameInput"],
        &["Workspace", "FileTree", "NameInput"],
        &["Workspace", "NameInput"],
        &["Workspace", "AgentTab", "FolderPicker", "NameInput"],
        &["Workspace", "HostPicker", "NameInput"],
        &["Workspace", "BrowserTab", "AddressField", "NameInput"],
    ];
    for stack in boxes {
        let keys: [(&str, Box<dyn Action>); 3] = [
            ("cmd-c", Box::new(name_input::Copy)),
            ("cmd-x", Box::new(name_input::Cut)),
            ("cmd-v", Box::new(name_input::Paste)),
        ];
        for (key, action) in keys {
            let got = runs(&keymap, key, stack);
            assert!(
                got.partial_eq(&*action),
                "{key} in {stack:?}: {}",
                got.name()
            );
        }
    }
    // Out of a box, ⌘C is the file tab's and the terminal's again.
    assert!(runs(&keymap, "cmd-c", &["Workspace", "FileTab"]).partial_eq(&Copy));
    assert!(runs(&keymap, "cmd-v", TERMINAL).partial_eq(&Paste));
}

/// Settings' boxes (the Sound links, M11s) take ⌘V (your report, 2026-11-11: "textfield di
/// settings > sound, tidak bisa paste").
#[test]
fn command_v_pastes_into_a_settings_box() {
    let keymap = keymap();
    let settings_box: &[&str] = &["Preferences", "NameInput"];
    assert!(
        runs(&keymap, "cmd-v", settings_box).partial_eq(&fuxx_ui::components::name_input::Paste)
    );
}

#[test]
fn the_branch_switchers_keys_work_in_its_box() {
    let keymap = keymap();
    let switcher_box: &[&str] = &["Workspace", "BranchSwitcher", "NameInput"];
    assert!(runs(&keymap, "up", switcher_box).partial_eq(&crate::branch_switcher::SelectPrev));
    assert!(runs(&keymap, "down", switcher_box).partial_eq(&crate::branch_switcher::SelectNext));
    assert!(
        runs(&keymap, "cmd-v", switcher_box).partial_eq(&fuxx_ui::components::name_input::Paste)
    );
    assert!(
        runs(&keymap, "enter", switcher_box).partial_eq(&fuxx_ui::components::name_input::Confirm)
    );
    assert!(
        runs(&keymap, "escape", switcher_box).partial_eq(&fuxx_ui::components::name_input::Cancel)
    );
}

/// M11bp: ⌘Enter anywhere in it; ← → and ⇥ only where they are its own, else the caret's.
#[test]
fn the_branch_popups_arrows_are_the_carets_unless_it_says() {
    use crate::branch_switcher::{Flip, InWorktree, Left, Right};
    use fuxx_ui::components::name_input::{MoveLeft, MoveRight};
    let keymap = keymap();
    let runs = |key: &str, says: &str| {
        let popup = format!("BranchSwitcher {says}");
        runs(&keymap, key, &["Workspace", popup.trim(), "NameInput"])
    };
    for says in ["", "naming", "atend", "tree", "menu"] {
        assert!(runs("cmd-enter", says).partial_eq(&InWorktree), "{says}");
        let left = runs("left", says);
        match says {
            "tree" | "menu" => assert!(left.partial_eq(&Left), "{says}"),
            _ => assert!(left.partial_eq(&MoveLeft), "{says}"),
        }
        let right = runs("right", says);
        match says {
            "tree" | "atend" => assert!(right.partial_eq(&Right), "{says}"),
            _ => assert!(right.partial_eq(&MoveRight), "{says}"),
        }
    }
    assert!(runs("tab", "naming").partial_eq(&Flip));
}

#[test]
fn option_command_backslash_toggles_the_right_sidebar_wherever_the_focus_is() {
    let keymap = keymap();
    // A terminal, a browser page, a file tab (M11g; its key context is "FileTab").
    for stack in [TERMINAL, PAGE, &["Workspace", "FileTab"][..]] {
        let got = runs(&keymap, "alt-cmd-\\", stack);
        assert!(
            got.partial_eq(&ToggleRightSidebar),
            "alt-cmd-\\ in {stack:?}: {}",
            got.name()
        );
    }
    // ⌘\ is still the left sidebar's.
    assert!(runs(&keymap, "cmd-\\", TERMINAL).partial_eq(&ToggleSidebar));
}

#[test]
fn the_files_panel_keys_work_in_its_tree_and_its_filter_box() {
    use crate::files_panel::{
        BackToPane, CollapseSelected, ExpandSelected, OpenSelected, SelectNext, SelectPrev,
    };
    use fuxx_ui::components::name_input;
    let keymap = keymap();
    let tree: &[&str] = &["Workspace", "FileTree"];
    let filter_box: &[&str] = &["Workspace", "FileTree", "NameInput"];
    let keys: [(&str, Box<dyn Action>); 6] = [
        ("up", Box::new(SelectPrev)),
        ("down", Box::new(SelectNext)),
        ("right", Box::new(ExpandSelected)),
        ("left", Box::new(CollapseSelected)),
        ("enter", Box::new(OpenSelected)),
        ("escape", Box::new(BackToPane)),
    ];
    for (key, action) in &keys {
        let got = runs(&keymap, key, tree);
        assert!(
            got.partial_eq(action.as_ref()),
            "{key} in the tree: {}",
            got.name()
        );
    }
    // In the box, ↑ ↓ still move through the rows; Return and Escape are the box's (it
    // opens the selected row, or gives the keyboard back to the pane).
    assert!(runs(&keymap, "up", filter_box).partial_eq(&SelectPrev));
    assert!(runs(&keymap, "down", filter_box).partial_eq(&SelectNext));
    assert!(
        runs(&keymap, "enter", filter_box).partial_eq(&fuxx_ui::components::name_input::Confirm)
    );
    assert!(runs(&keymap, "escape", filter_box).partial_eq(&name_input::Cancel));
    let bound = |key: &str, stack: &[&str]| {
        let contexts: Vec<KeyContext> = stack
            .iter()
            .map(|c| KeyContext::parse(c).unwrap())
            .collect();
        let (found, _) = keymap.bindings_for_input(&[Keystroke::parse(key).unwrap()], &contexts);
        !found.is_empty()
    };
    // ← → don't open or close folders from the box (a filter's rows show every match's
    // folder open, so it would change the tree out of sight): they move its caret.
    assert!(runs(&keymap, "left", filter_box).partial_eq(&name_input::MoveLeft));
    assert!(runs(&keymap, "right", filter_box).partial_eq(&name_input::MoveRight));
    let _ = bound;
    // Not in a terminal.
    assert!(!bound("up", TERMINAL), "↑ stays the terminal's");
}

#[test]
fn the_file_tab_keys_work_in_the_tab_and_its_find_box() {
    use crate::file_tab::{CloseFind, Find, FindNext, FindPrev};
    use fuxx_ui::components::name_input;
    let keymap = keymap();
    let tab: &[&str] = &["Workspace", "FileTab"];
    let find_box: &[&str] = &["Workspace", "FileTab", "NameInput"];
    // ⌘C: the file's selection from the tab, the box's from the box (chore 53).
    let keys: [(&str, Box<dyn Action>); 5] = [
        ("cmd-f", Box::new(Find)),
        ("cmd-g", Box::new(FindNext)),
        ("cmd-shift-g", Box::new(FindPrev)),
        ("ctrl-tab", Box::new(NextTab)),
        ("ctrl-shift-tab", Box::new(PrevTab)),
    ];
    for (key, action) in &keys {
        for stack in [tab, find_box] {
            let got = runs(&keymap, key, stack);
            assert!(
                got.partial_eq(action.as_ref()),
                "{key} in {stack:?}: {}",
                got.name()
            );
        }
    }
    // Esc closes the find bar from the tab; in the box it is the box's (which closes it).
    assert!(runs(&keymap, "escape", tab).partial_eq(&CloseFind));
    assert!(runs(&keymap, "escape", find_box).partial_eq(&name_input::Cancel));
    // ⌘F, ⌘G stay out of terminals and browser tabs.
    let bound = |key: &str, stack: &[&str]| {
        let contexts: Vec<KeyContext> = stack
            .iter()
            .map(|c| KeyContext::parse(c).unwrap())
            .collect();
        let (found, _) = keymap.bindings_for_input(&[Keystroke::parse(key).unwrap()], &contexts);
        !found.is_empty()
    };
    for key in ["cmd-f", "cmd-g", "cmd-shift-g"] {
        assert!(!bound(key, TERMINAL), "{key} in a terminal");
        assert!(!bound(key, PAGE), "{key} in a browser tab");
    }
}

#[test]
fn the_fold_keys_work_in_the_file_tab() {
    use crate::file_tab::{FoldHere, UnfoldHere};
    let keymap = keymap();
    let tab: &[&str] = &["Workspace", "FileTab"];
    assert!(runs(&keymap, "alt-cmd-[", tab).partial_eq(&FoldHere));
    assert!(runs(&keymap, "alt-cmd-]", tab).partial_eq(&UnfoldHere));
    let bound = |key: &str, stack: &[&str]| {
        let contexts: Vec<KeyContext> = stack
            .iter()
            .map(|c| KeyContext::parse(c).unwrap())
            .collect();
        let (found, _) = keymap.bindings_for_input(&[Keystroke::parse(key).unwrap()], &contexts);
        found
            .iter()
            .any(|b| b.action().partial_eq(&FoldHere) || b.action().partial_eq(&UnfoldHere))
    };
    for key in ["alt-cmd-[", "alt-cmd-]"] {
        assert!(!bound(key, TERMINAL), "{key} folds nothing in a terminal");
    }
}

#[test]
fn cmd_enter_asks_in_the_file_tab_only() {
    use crate::file_tab::AskAgent;
    let keymap = keymap();
    let tab: &[&str] = &["Workspace", "FileTab"];
    assert!(runs(&keymap, "cmd-enter", tab).partial_eq(&AskAgent));
    let find_box: &[&str] = &["Workspace", "FileTab", "NameInput"];
    for stack in [TERMINAL, PAGE, find_box] {
        let contexts: Vec<KeyContext> = stack
            .iter()
            .map(|c| KeyContext::parse(c).unwrap())
            .collect();
        let (found, _) =
            keymap.bindings_for_input(&[Keystroke::parse("cmd-enter").unwrap()], &contexts);
        assert!(
            !found.iter().any(|b| b.action().partial_eq(&AskAgent)),
            "cmd-enter asks nothing in {stack:?}"
        );
    }
}

#[test]
fn the_change_keys_work_in_the_file_tab_only() {
    use crate::file_tab::{NextChange, PrevChange};
    let keymap = keymap();
    let tab: &[&str] = &["Workspace", "FileTab"];
    assert!(runs(&keymap, "alt-up", tab).partial_eq(&PrevChange));
    assert!(runs(&keymap, "alt-down", tab).partial_eq(&NextChange));
    for key in ["alt-up", "alt-down"] {
        let contexts: Vec<KeyContext> = TERMINAL
            .iter()
            .map(|c| KeyContext::parse(c).unwrap())
            .collect();
        let (found, _) = keymap.bindings_for_input(&[Keystroke::parse(key).unwrap()], &contexts);
        assert!(
            !found
                .iter()
                .any(|b| b.action().partial_eq(&PrevChange) || b.action().partial_eq(&NextChange)),
            "{key} steps no change in a terminal"
        );
    }
}

#[test]
fn the_file_menu_offers_a_new_workspace_and_a_new_tab() {
    let items = new_items();
    let named: Vec<(String, bool, bool)> = items
        .iter()
        .map(|item| match item {
            MenuItem::Action { name, action, .. } => (
                name.to_string(),
                action.partial_eq(&NewWorkspace),
                action.partial_eq(&NewTab),
            ),
            _ => panic!("only actions"),
        })
        .collect();
    assert_eq!(
        named,
        [
            ("New Workspace".to_string(), true, false),
            ("New Tab".to_string(), false, true)
        ]
    );
}

#[test]
fn every_new_item_in_the_file_menu_says_what_it_makes() {
    let menu = file_menu(vec![]);
    let named: Vec<String> = menu
        .items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action { name, .. } => Some(name.to_string()),
            MenuItem::Submenu(menu) => Some(format!("{} ▸", menu.name)),
            _ => None,
        })
        .take(6)
        .collect();
    assert_eq!(
        named,
        [
            "New Workspace",
            "New Tab",
            "New Tab in Workspace Folder",
            "New Workspace in Folder…",
            "New SSH Workspace…",
            "New Agent Workspace ▸"
        ]
    );
}

#[test]
fn the_file_menu_goes_to_the_palette_then_a_workspace_then_what_needs_you() {
    let menu = file_menu(vec![]);
    let named: Vec<(String, Box<dyn Action>)> = menu
        .items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action { name, action, .. } => Some((name.to_string(), action.boxed_clone())),
            _ => None,
        })
        .collect();
    let at = named
        .iter()
        .position(|(name, _)| name == "Command Palette\u{2026}")
        .expect("Command Palette…");
    assert!(named[at].1.partial_eq(&OpenPalette));
    assert_eq!(named[at + 1].0, "Go to Workspace\u{2026}");
    assert!(named[at + 1].1.partial_eq(&OpenSwitcher));
    assert_eq!(named[at + 2].0, "Go to What Needs You");
    assert!(named[at + 2].1.partial_eq(&NextNeedingYou));
}

#[test]
fn the_quit_item_says_how_many_sessions_keep_running() {
    assert_eq!(quit_title(0), "Quit fuxx");
    assert_eq!(quit_title(1), "Quit fuxx (1 session keeps running)");
    assert_eq!(quit_title(4), "Quit fuxx (4 sessions keep running)");
}

/// The browser's page keys are bound last: on equal depth the later binding wins, so ⌘R or ⌘[ in the address field reaches
/// the page and not fuxx's rename or panes (Arch 4a: the browser's crate gives them, `key_bindings` puts them).
#[test]
fn the_page_s_keys_come_last() {
    let said = |bindings: Vec<KeyBinding>| -> Vec<(String, String, &'static str)> {
        let keys = |b: &KeyBinding| b.keystrokes().iter().map(|k| k.unparse()).collect();
        let context = |b: &KeyBinding| b.predicate().map(|p| p.to_string()).unwrap_or_default();
        bindings
            .iter()
            .map(|b| (keys(b), context(b), b.action().name()))
            .collect()
    };
    let page = said(fuxx_browser_ui::tab::page_bindings());
    let all = said(key_bindings());
    assert_eq!(page.len(), 16, "each key for the tab and for its field");
    assert_eq!(all[all.len() - page.len()..], page);
}

/// Every action of the browser tab is known to GPUI by its name, so its keys and the palette's rows do something. (An
/// action in a library crate registers itself only if the linker keeps it.)
#[test]
fn the_browser_s_actions_are_registered() {
    let cx = gpui::TestAppContext::single();
    let known = cx.read(|cx| cx.all_action_names().to_vec());
    for name in [
        "FocusAddress",
        "SuggestPrev",
        "SuggestNext",
        "Reload",
        "GoBack",
        "GoForward",
        "ZoomIn",
        "ZoomOut",
        "ResetZoom",
        "PointAt",
    ] {
        let name = format!("browser_tab::{name}");
        assert!(known.contains(&name.as_str()), "{name} isn't registered");
    }
}

/// An action GPUI doesn't know by name, as one a linker dropped would be.
#[derive(Clone, Default, PartialEq, gpui::Action)]
#[action(namespace = main_tests, no_json, no_register)]
struct Dropped;

/// The actions under a menu's items, its submenus' too.
fn menu_actions(items: &[MenuItem]) -> Vec<&'static str> {
    items
        .iter()
        .flat_map(|item| match item {
            MenuItem::Action { action, .. } => vec![action.name()],
            MenuItem::Submenu(menu) => menu_actions(&menu.items),
            _ => vec![],
        })
        .collect()
}

/// Every action a key, a palette row or a menu item runs is known to GPUI by its name. One in a library crate registers
/// itself only if the linker keeps it (Arch 4b: the terminal's left the app).
#[test]
fn every_action_the_app_binds_or_lists_is_registered() {
    use crate::palette_items::{COMMANDS, Run};
    let cx = gpui::TestAppContext::single();
    let known = cx.read(|cx| cx.all_action_names().to_vec());
    let missing = |names: Vec<&'static str>| -> Vec<&'static str> {
        names.into_iter().filter(|n| !known.contains(n)).collect()
    };
    let bound: Vec<&str> = key_bindings().iter().map(|b| b.action().name()).collect();
    let listed: Vec<&str> = COMMANDS
        .iter()
        .filter_map(|c| match c.run {
            Run::Action(make) => Some(make().name()),
            Run::NewBrowserTab => None,
        })
        .collect();
    let menus = [edit_menu(), file_menu(vec![]), view_menu(), window_menu()];
    let in_menus: Vec<&str> = menus.iter().flat_map(|m| menu_actions(&m.items)).collect();
    assert!(bound.len() > 100 && listed.len() > 30 && in_menus.len() > 20);
    assert_eq!(missing(vec![Dropped.name()]), ["main_tests::Dropped"]);
    assert_eq!(missing([bound, listed, in_menus].concat()), [""; 0]);
}
