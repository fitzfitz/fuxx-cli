// The Keyboard Shortcuts list: what fuxx's key-binding table says, in groups, ready to show.
// Pure: it reads the bindings and builds text. The panel that shows it is elsewhere.

use fuxx_text::fuzzy::Needle;
use gpui::KeyBinding;

/// The panel's sections, in the order they appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShortcutGroup {
    Workspaces,
    Tabs,
    Panes,
    Terminal,
    BrowserPages,
    WindowAndApp,
}

impl ShortcutGroup {
    /// The section's heading.
    pub fn label(self) -> &'static str {
        match self {
            ShortcutGroup::Workspaces => "Workspaces",
            ShortcutGroup::Tabs => "Tabs",
            ShortcutGroup::Panes => "Panes",
            ShortcutGroup::Terminal => "Terminal",
            ShortcutGroup::BrowserPages => "Browser pages",
            ShortcutGroup::WindowAndApp => "Window & app",
        }
    }
}

/// One line of the list: what a shortcut does, and its keys as they are written on a Mac.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutRow {
    pub group: ShortcutGroup,
    pub name: &'static str,
    pub keys: String,
}

/// What the list does with a bound action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Describe {
    /// Shown, in this group, under this name.
    Listed(ShortcutGroup, &'static str),
    /// Bound, but not worth a line (a text box's own keys, a menu's, a picker's).
    Unlisted,
    /// Not known here. A test fails on this, so a new binding gets a decision.
    Unknown,
}

/// Where an action goes in the list. `action` is GPUI's `Action::name()`.
pub fn describe(action: &str) -> Describe {
    use Describe::{Listed, Unlisted};
    use ShortcutGroup::*;
    match action {
        "workspace::NewWorkspace" => Listed(Workspaces, "New Workspace"),
        "workspace::NewSessionInFolder" => Listed(Workspaces, "New Workspace in Folder\u{2026}"),
        "workspace::NewSshSession" => Listed(Workspaces, "New SSH Workspace\u{2026}"),
        "workspace::RenameSession" => Listed(Workspaces, "Rename Workspace\u{2026}"),
        "workspace::OpenSwitcher" => Listed(Workspaces, "Go to Workspace\u{2026}"),
        "workspace::NextNeedingYou" => Listed(Workspaces, "Go to What Needs You"),
        "workspace::AnswerWaitingQuestion" => Listed(Workspaces, "Answer Waiting Question"),
        "workspace::OpenBrowser" => Listed(Workspaces, "Open Browser\u{2026}"),
        "workspace::NextSession" => Listed(Workspaces, "Next workspace"),
        "workspace::PrevSession" => Listed(Workspaces, "Previous workspace"),
        "workspace::SelectSession1"
        | "workspace::SelectSession2"
        | "workspace::SelectSession3"
        | "workspace::SelectSession4"
        | "workspace::SelectSession5"
        | "workspace::SelectSession6"
        | "workspace::SelectSession7"
        | "workspace::SelectSession8"
        | "workspace::SelectSession9" => Listed(Workspaces, "Go to workspace 1\u{2013}9"),
        "workspace::LaunchPreset1"
        | "workspace::LaunchPreset2"
        | "workspace::LaunchPreset3"
        | "workspace::LaunchPreset4"
        | "workspace::LaunchPreset5"
        | "workspace::LaunchPreset6"
        | "workspace::LaunchPreset7"
        | "workspace::LaunchPreset8"
        | "workspace::LaunchPreset9" => Listed(Workspaces, "Start agent preset 1\u{2013}9"),

        "workspace::NewTab" => Listed(Tabs, "New Tab"),
        "workspace::NewTabInWorkspaceFolder" => Listed(Tabs, "New Tab in Workspace Folder"),
        "workspace::CloseSession" => Listed(Tabs, "Close Tab"),
        "workspace::NextTab" => Listed(Tabs, "Next tab"),
        "workspace::PrevTab" => Listed(Tabs, "Previous tab"),
        "agent_tab::PrevLane" => Listed(Tabs, "Previous Subagent"),
        "agent_tab::FocusTracks" => Listed(Tabs, "Step Through the Latest Busy Step"),
        "agent_tab::TogglePlan" => Listed(Tabs, "Show the Plan's Progress"),
        "agent_tab::NextLane" => Listed(Tabs, "Next Subagent"),
        "agent_tab::CycleMode" => Listed(Tabs, "Next Agent Mode"),
        // The agent box (chores after M11ar): Tab takes the agent's guess; ↑/↓ recall prompts.
        "composer::TakeSuggestion" => Listed(Tabs, "Take Agent Suggestion"),
        "agent_tab::HistoryUp" => Listed(Tabs, "Previous Prompt"),
        "agent_tab::HistoryDown" => Listed(Tabs, "Next Prompt"),
        "file_tab::Find" => Listed(Tabs, "Find in File\u{2026}"),
        "file_tab::FindNext" => Listed(Tabs, "Find Next"),
        "file_tab::FindPrev" => Listed(Tabs, "Find Previous"),
        "file_tab::FoldHere" => Listed(Tabs, "Fold"),
        "file_tab::UnfoldHere" => Listed(Tabs, "Unfold"),
        "file_tab::FoldAll" => Listed(Tabs, "Fold All"),
        "file_tab::UnfoldAll" => Listed(Tabs, "Unfold All"),
        "file_tab::ShowAllUnchanged" => Listed(Tabs, "Show All Unchanged Lines"),
        "file_tab::PrevChange" => Listed(Tabs, "Previous Change"),
        "file_tab::NextChange" => Listed(Tabs, "Next Change"),

        "workspace::SplitRight" => Listed(Panes, "Split Right"),
        "workspace::SplitDown" => Listed(Panes, "Split Down"),
        "workspace::PrevPane" => Listed(Panes, "Previous Pane"),
        "workspace::NextPane" => Listed(Panes, "Next Pane"),
        "workspace::FocusPaneLeft" => Listed(Panes, "Focus Pane Left"),
        "workspace::FocusPaneRight" => Listed(Panes, "Focus Pane Right"),
        "workspace::FocusPaneUp" => Listed(Panes, "Focus Pane Up"),
        "workspace::FocusPaneDown" => Listed(Panes, "Focus Pane Down"),
        "workspace::EqualizePanes" => Listed(Panes, "Equalize Panes"),

        "terminal::Copy" => Listed(Terminal, "Copy"),
        "terminal::Paste" => Listed(Terminal, "Paste"),
        "terminal::ScrollPageUp" => Listed(Terminal, "Scroll up a page"),
        "terminal::ScrollPageDown" => Listed(Terminal, "Scroll down a page"),
        "terminal::PrevCommand" => Listed(Terminal, "Previous command"),
        "terminal::NextCommand" => Listed(Terminal, "Next command"),
        "terminal::CopyCommandOutput" => Listed(Terminal, "Copy command output"),

        "browser_tab::FocusAddress" => Listed(BrowserPages, "Address field"),
        "browser_tab::Reload" => Listed(BrowserPages, "Reload"),
        "browser_tab::GoBack" => Listed(BrowserPages, "Back"),
        "browser_tab::GoForward" => Listed(BrowserPages, "Forward"),
        "browser_tab::ZoomIn" => Listed(BrowserPages, "Zoom in"),
        "browser_tab::ZoomOut" => Listed(BrowserPages, "Zoom out"),
        "browser_tab::ResetZoom" => Listed(BrowserPages, "Actual size"),
        "browser_tab::PointAt" => Listed(BrowserPages, "Point or draw a box"),

        "fuxx::Quit" => Listed(WindowAndApp, "Quit fuxx"),
        "fuxx::QuitAndEndSessions" => Listed(WindowAndApp, "Quit fuxx and End All Sessions"),
        "fuxx::OpenPreferences" => Listed(WindowAndApp, "Preferences\u{2026}"),
        "fuxx::Hide" => Listed(WindowAndApp, "Hide fuxx"),
        "window::Minimize" => Listed(WindowAndApp, "Minimize"),
        "workspace::ToggleSidebar" => Listed(WindowAndApp, "Toggle Sidebar"),
        "workspace::ToggleRightSidebar" => Listed(WindowAndApp, "Toggle Right Sidebar"),
        "view::Bigger" => Listed(WindowAndApp, "Bigger"),
        "view::Smaller" => Listed(WindowAndApp, "Smaller"),
        "view::ActualSize" => Listed(WindowAndApp, "Actual Size"),
        "help::ShowShortcuts" => Listed(WindowAndApp, "Keyboard Shortcuts"),
        "workspace::OpenPalette" => Listed(WindowAndApp, "Command Palette\u{2026}"),
        // Batch 3, chore 4: the right-click menu from the keyboard.
        "context_menu::ShowMenu" => Listed(WindowAndApp, "Show Context Menu"),

        "browser_tab::SuggestPrev"
        | "browser_tab::SuggestNext"
        | "tab_menu::Dismiss"
        | "edit::Cut"
        | "edit::SelectAll"
        | "help_panel::ScrollUp"
        | "help_panel::ScrollDown"
        // A file tab's Esc (it closes the find bar).
        | "file_tab::CloseFind"
        // M11ag: a file tab's ⌘↵ (Ask), named on its selection bar's button; no help row or
        // palette command is in the plan.
        | "file_tab::AskAgent"
        // M11aq: the commit field's ⌘↵, named in its placeholder ("Message (⌘↵ to commit)").
        | "commit_line::CommitStaged" => Unlisted,
        other if other.starts_with("name_input::") => Unlisted,
        other if other.starts_with("composer::") => Unlisted,
        // The agent tab's `@` file list's arrows (while it is open only).
        "agent_tab::AtUp" | "agent_tab::AtDown" => Unlisted,
        // The rewind pick's keys (batch 3, chore 2): only while it is on (Esc Esc in the box).
        "agent_tab::PickUp"
        | "agent_tab::PickDown"
        | "agent_tab::PickRewind"
        | "agent_tab::PickFork"
        | "agent_tab::PickCopy"
        | "agent_tab::PickLeave" => Unlisted,
        // The question card's keys (batch 3, chore 8): only while it has them.
        other if other.starts_with("agent_tab::Ask") => Unlisted,
        // The tool modal's own Esc and ↑/↓ (spec A §B), as the @ list's.
        "agent_tab::ModalBack" | "agent_tab::ModalPrev" | "agent_tab::ModalNext"
        | "agent_tab::CloseImage" => Unlisted,
        // A busy step's tracks' own ←/→, Enter and Esc (the agent activity chore): only while
        // its group has the keys.
        other if other.starts_with("agent_tab::Track") => Unlisted,
        // The folder picker's own ↑/↓ and ⌘1…⌘8 (the 2026-11-25 chores): only while it is open,
        // its footer and its rows' key caps say them.
        other if other.starts_with("agent_tab::Folder") => Unlisted,
        other if other.starts_with("host_picker::") => Unlisted,
        other if other.starts_with("palette::") => Unlisted,
        // The right-click menu's own ↑↓, ↩ and Esc (while it is open only).
        "context_menu::MenuUp"
        | "context_menu::MenuDown"
        | "context_menu::MenuChoose"
        | "context_menu::MenuDismiss" => Unlisted,
        // The + menu's own ↑↓←→ (its box's keys, as the palette's).
        other if other.starts_with("new_tab_menu::") => Unlisted,
        // The branch switcher's arrows (in its panel only).
        other if other.starts_with("branch_switcher::") => Unlisted,
        // The Files panel's arrows, Return and Escape (in the panel only).
        other if other.starts_with("file_tree::") => Unlisted,
        _ => Describe::Unknown,
    }
}

/// A keystroke as a Mac writes it: modifiers in the order ⌃⌥⇧⌘, then the key. `cmd-shift-d` is
/// `⇧⌘D`. A key macOS reports with shift folded in (`}`, `{`) is shown as its shift-key pair.
pub fn key_label(keystroke: &str) -> String {
    let (mut ctrl, mut alt, mut shift, mut cmd) = (false, false, false, false);
    let mut rest = keystroke;
    loop {
        if let Some(r) = rest.strip_prefix("ctrl-") {
            ctrl = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("alt-") {
            alt = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("shift-") {
            shift = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("cmd-") {
            cmd = true;
            rest = r;
        } else {
            break;
        }
    }
    let key = match rest {
        "}" => {
            shift = true;
            "]".to_string()
        }
        "{" => {
            shift = true;
            "[".to_string()
        }
        "left" => "\u{2190}".to_string(),
        "right" => "\u{2192}".to_string(),
        "up" => "\u{2191}".to_string(),
        "down" => "\u{2193}".to_string(),
        "pageup" => "\u{21de}".to_string(),
        "pagedown" => "\u{21df}".to_string(),
        "tab" => "\u{21e5}".to_string(),
        "enter" => "\u{21a9}".to_string(),
        "escape" => "\u{238b}".to_string(),
        "backspace" => "\u{232b}".to_string(),
        "space" => "Space".to_string(),
        other => other.to_uppercase(),
    };
    let mut label = String::new();
    for (on, symbol) in [
        (ctrl, '\u{2303}'),
        (alt, '\u{2325}'),
        (shift, '\u{21e7}'),
        (cmd, '\u{2318}'),
    ] {
        if on {
            label.push(symbol);
        }
    }
    label + &key
}

/// Each binding's action name and keystroke text (`cmd-shift-d`; a chord's keystrokes spaced).
pub fn binding_pairs(bindings: &[KeyBinding]) -> Vec<(String, String)> {
    bindings
        .iter()
        .map(|binding| {
            let keys: Vec<String> = binding.keystrokes().iter().map(|k| k.unparse()).collect();
            (binding.action().name().to_string(), keys.join(" "))
        })
        .collect()
}

/// The list: only `Listed` actions, groups in enum order, lines in the order first bound, an
/// action's keys joined (the same line for several actions, as the nine workspace keys are).
pub fn shortcut_rows(pairs: &[(String, String)]) -> Vec<ShortcutRow> {
    // (group, name, keystroke texts) in first-seen order.
    let mut merged: Vec<(ShortcutGroup, &'static str, Vec<&str>)> = Vec::new();
    for (action, keystroke) in pairs {
        let Describe::Listed(group, name) = describe(action) else {
            continue;
        };
        match merged.iter_mut().find(|m| m.0 == group && m.1 == name) {
            Some(entry) => {
                if !entry.2.contains(&keystroke.as_str()) {
                    entry.2.push(keystroke);
                }
            }
            None => merged.push((group, name, vec![keystroke])),
        }
    }
    // A stable sort keeps first-seen order within a group.
    merged.sort_by_key(|m| m.0);
    merged
        .into_iter()
        .map(|(group, name, keystrokes)| ShortcutRow {
            group,
            name,
            keys: join_keys(&keystrokes),
        })
        .collect()
}

/// Keystroke texts as one row writes them: two joined with a slash, three or more as a range
/// (`⌘1 – ⌘9`).
fn join_keys(keystrokes: &[&str]) -> String {
    let labels: Vec<String> = keystrokes.iter().map(|k| key_label(k)).collect();
    match labels.as_slice() {
        [first, .., last] if labels.len() >= 3 => format!("{first} \u{2013} {last}"),
        _ => labels.join(" / "),
    }
}

/// An action's keys as its shortcut row shows them: each keystroke bound to it, first-seen order,
/// as `key_label` writes it, joined. None when it is unbound.
pub fn keys_for(pairs: &[(String, String)], action: &str) -> Option<String> {
    let mut keystrokes: Vec<&str> = Vec::new();
    for (a, keystroke) in pairs {
        if a == action && !keystrokes.contains(&keystroke.as_str()) {
            keystrokes.push(keystroke);
        }
    }
    (!keystrokes.is_empty()).then(|| join_keys(&keystrokes))
}

/// Whether a search box's text finds a row: in its name, its group's label or its keys, ignoring case. Keys
/// may be typed as the symbols (`⌘d`) or as words (`cmd d`, `cmd-d`).
pub fn row_matches(row: &ShortcutRow, query: &str) -> bool {
    let needle = Needle::new(query.trim());
    if needle.is_empty() {
        return true;
    }
    needle.in_text(row.name)
        || needle.in_text(row.group.label())
        || needle.in_text(&row.keys)
        || Needle::new(&key_label(&query.trim().to_lowercase().replace(' ', "-")))
            .in_text(&row.keys)
}

#[cfg(test)]
#[path = "help_shortcuts_tests.rs"]
mod tests;
