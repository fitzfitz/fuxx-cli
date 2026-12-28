//! The ⌘K palette's keys, scopes and Recent list, its sources (every action, setting and
//! workspace) and `compose`, which turns them and the query into the list's lines (M11j). Pure.

use fuxx_ui::components::list;
use std::path::{Path, PathBuf};

use std::cmp::Reverse;

use crate::help_shortcuts::{ShortcutGroup, key_label, keys_for};
use crate::preferences::{PaletteSetting, Section};
use crate::switcher::{Entry, urgency_order};
use fuxx_text::fuzzy::{LOOSE, NUMBER, Needle, fuzzy, loose};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Workspace,
    Action,
    File,
    Setting,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Workspace(u64),
    Action(&'static str),
    Preset(usize),
    /// A new agent tab of the provider of this name in the focused pane (M11aa: the + menu's
    /// agent rows).
    NewAgent(&'static str),
    File(PathBuf),
    Setting(&'static str),
    More(Kind),
}

impl Key {
    pub fn kind(&self) -> Kind {
        match self {
            Key::Workspace(_) => Kind::Workspace,
            Key::Action(_) | Key::Preset(_) | Key::NewAgent(_) => Kind::Action,
            Key::File(_) => Kind::File,
            Key::Setting(_) => Kind::Setting,
            Key::More(k) => *k,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Scope {
    #[default]
    All,
    Actions,
    Workspaces,
    Files,
    Settings,
}

impl Scope {
    pub const ALL: [Scope; 5] = [
        Scope::All,
        Scope::Actions,
        Scope::Workspaces,
        Scope::Files,
        Scope::Settings,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Scope::All => "All",
            Scope::Actions => "Actions",
            Scope::Workspaces => "Workspaces",
            Scope::Files => "Files",
            Scope::Settings => "Settings",
        }
    }
    pub fn placeholder(self) -> &'static str {
        match self {
            Scope::All => "Search actions, workspaces, files and settings",
            Scope::Actions => "Run an action",
            Scope::Workspaces => "Go to a workspace \u{2014} number, name, group or question",
            Scope::Files => "Open a file",
            Scope::Settings => "Find a setting",
        }
    }
    fn index(self) -> usize {
        Scope::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
    pub fn next(self) -> Scope {
        self.stepped(1)
    }
    pub fn prev(self) -> Scope {
        self.stepped(-1)
    }
    fn stepped(self, delta: i32) -> Scope {
        let at = list::step(Some(self.index()), Scope::ALL.len(), delta, &list::WRAP);
        Scope::ALL[at.unwrap_or(0)]
    }
    pub fn kind(self) -> Option<Kind> {
        match self {
            Scope::All => None,
            Scope::Actions => Some(Kind::Action),
            Scope::Workspaces => Some(Kind::Workspace),
            Scope::Files => Some(Kind::File),
            Scope::Settings => Some(Kind::Setting),
        }
    }
    pub fn of(kind: Kind) -> Scope {
        match kind {
            Kind::Action => Scope::Actions,
            Kind::Workspace => Scope::Workspaces,
            Kind::File => Scope::Files,
            Kind::Setting => Scope::Settings,
        }
    }
}

/// On All only, a query starting with `>` searches Actions (the rest trimmed at its start).
pub fn parse_query(scope: Scope, text: &str) -> (Scope, &str) {
    match (scope, text.strip_prefix('>')) {
        (Scope::All, Some(rest)) => (Scope::Actions, rest.trim_start()),
        _ => (scope, text),
    }
}

/// The box's text once a scope is chosen (a chip, Tab, ⇧Tab, ⌘P, a `… more` row), when it
/// changes: a `>` typed on All was the Actions shortcut, so choosing a scope replaces it and the
/// `>` goes (with the spaces after it). None: the text is kept as typed.
pub fn text_for_scope(base: Scope, text: &str) -> Option<&str> {
    match (base, text.strip_prefix('>')) {
        (Scope::All, Some(rest)) => Some(rest.trim_start()),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Open,
    Close,
    Rescope,
}

/// Closed: open. Open on the asked scope: close. Open on another: rescope (text kept).
pub fn palette_step(open: Option<Scope>, asked: Scope) -> Step {
    match open {
        None => Step::Open,
        Some(s) if s == asked => Step::Close,
        Some(_) => Step::Rescope,
    }
}

pub const RECENT_MAX: usize = 20;
pub const RECENT_SHOWN: usize = 5;

#[derive(Clone, Default, Debug)]
pub struct Recent {
    keys: Vec<Key>,
}

impl Recent {
    pub fn push(&mut self, key: Key) {
        if matches!(key, Key::More(_)) {
            return;
        }
        self.keys.retain(|k| *k != key);
        self.keys.insert(0, key);
        self.keys.truncate(RECENT_MAX);
    }
    pub fn iter(&self) -> impl Iterator<Item = &Key> {
        self.keys.iter()
    }
    pub fn rank(&self, key: &Key) -> Option<usize> {
        self.keys.iter().position(|k| k == key)
    }
}

/// Where an action works: anywhere, or only with that kind of tab focused when the palette
/// opened (`Persistent`: anywhere, while persistent sessions are on; `TerminalInRepo`: a terminal
/// in a repo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Anywhere,
    Terminal,
    File,
    Browser,
    TerminalOrFile,
    Persistent,
    /// A terminal in front whose folder is in a git repo here (not over SSH).
    TerminalInRepo,
    /// An agent tab in front (batch 3, chore 2: Rewind Last Prompt).
    Agent,
}

/// The kind of tab that had the focus when the palette opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focused {
    Terminal,
    Browser,
    File,
    /// An agent tab (M11aa): only the actions that apply anywhere (none of a terminal's, a
    /// file's or a browser's).
    Agent,
    Nothing,
}

pub fn applies(place: Place, focused: Focused, persistent: bool, in_repo: bool) -> bool {
    match place {
        Place::Anywhere => true,
        Place::Terminal => focused == Focused::Terminal,
        Place::File => focused == Focused::File,
        Place::Browser => focused == Focused::Browser,
        Place::TerminalOrFile => matches!(focused, Focused::Terminal | Focused::File),
        Place::Persistent => persistent,
        Place::TerminalInRepo => focused == Focused::Terminal && in_repo,
        Place::Agent => focused == Focused::Agent,
    }
}

/// How a command runs: its GPUI action, dispatched as its key would be, or New Browser Tab (the
/// + menu's method on the focused pane).
#[derive(Clone, Copy)]
pub enum Run {
    Action(fn() -> Box<dyn gpui::Action>),
    NewBrowserTab,
}

pub struct Command {
    pub name: &'static str,
    pub group: ShortcutGroup,
    pub keywords: &'static str,
    pub place: Place,
    pub run: Run,
}

fn act<A: gpui::Action + Default>() -> Box<dyn gpui::Action> {
    Box::new(A::default())
}

const fn cmd(
    name: &'static str,
    group: ShortcutGroup,
    keywords: &'static str,
    place: Place,
    run: Run,
) -> Command {
    Command {
        name,
        group,
        keywords,
        place,
        run,
    }
}

/// The agent presets' `Start` rows come right after this one.
const OPEN_BROWSER: &str = "Open Browser\u{2026}";

/// Every palette action, in its order (the agent presets' rows come from `action_rows`).
pub static COMMANDS: &[Command] = {
    use crate::file_tab::{
        Find, FindNext, FindPrev, FoldAll, NextChange, PrevChange, ShowAllUnchanged, UnfoldAll,
    };
    use crate::workspace::*;
    use crate::{
        ActualSize, Bigger, CheckForUpdates, Hide, Minimize, OpenPreferences, Quit,
        QuitAndEndSessions, ReportIssue, ShowCommands, ShowLogs, ShowNotificationStatus,
        ShowShortcuts, ShowWelcome, ShowWelcomeTips, Smaller, Zoom,
    };
    use Place::{Anywhere as A, Browser as B, File as F, Persistent as P, Terminal as T};
    use ShortcutGroup::*;
    use fuxx_browser_ui::tab::{
        FocusAddress, GoBack, GoForward, PointAt, Reload, ResetZoom, ZoomIn, ZoomOut,
    };
    use fuxx_terminal_ui::actions::{
        CopyCommand, CopyCommandAndOutput, CopyCommandOutput, NextCommand, Paste, PrevCommand,
        RerunCommand, ScrollPageDown, ScrollPageUp,
    };
    use fuxx_workspace::actions::{Copy, SwitchBranch};
    const TF: Place = Place::TerminalOrFile;
    &[
        cmd(
            "New Workspace",
            Workspaces,
            "",
            A,
            Run::Action(act::<NewWorkspace>),
        ),
        cmd(
            "New Workspace in Folder\u{2026}",
            Workspaces,
            "open folder",
            A,
            Run::Action(act::<NewSessionInFolder>),
        ),
        cmd(
            "New SSH Workspace\u{2026}",
            Workspaces,
            "ssh host remote",
            A,
            Run::Action(act::<NewSshSession>),
        ),
        cmd(
            "Rename Workspace\u{2026}",
            Workspaces,
            "",
            A,
            Run::Action(act::<RenameSession>),
        ),
        cmd(
            "Move Workspace Up",
            Workspaces,
            "",
            A,
            Run::Action(act::<MoveSessionUp>),
        ),
        cmd(
            "Move Workspace Down",
            Workspaces,
            "",
            A,
            Run::Action(act::<MoveSessionDown>),
        ),
        cmd(
            "Switch branch\u{2026}",
            Workspaces,
            "git checkout",
            Place::TerminalInRepo,
            Run::Action(act::<SwitchBranch>),
        ),
        cmd(
            "Next Workspace",
            Workspaces,
            "",
            A,
            Run::Action(act::<NextSession>),
        ),
        cmd(
            "Previous Workspace",
            Workspaces,
            "",
            A,
            Run::Action(act::<PrevSession>),
        ),
        cmd(
            "Go to What Needs You",
            Workspaces,
            "waiting done urgent",
            A,
            Run::Action(act::<NextNeedingYou>),
        ),
        cmd(
            ANSWER_WAITING,
            Workspaces,
            "agent ask choose reply question waiting",
            A,
            Run::Action(act::<AnswerWaitingQuestion>),
        ),
        cmd(
            OPEN_BROWSER,
            Workspaces,
            "web url address",
            A,
            Run::Action(act::<OpenBrowser>),
        ),
        cmd("New Tab", Tabs, "", A, Run::Action(act::<NewTab>)),
        cmd(
            "New Tab in Workspace Folder",
            Tabs,
            "fresh",
            A,
            Run::Action(act::<NewTabInWorkspaceFolder>),
        ),
        cmd("New Browser Tab", Tabs, "web", A, Run::NewBrowserTab),
        cmd("Close Tab", Tabs, "", A, Run::Action(act::<CloseSession>)),
        cmd("Next Tab", Tabs, "", A, Run::Action(act::<NextTab>)),
        cmd("Previous Tab", Tabs, "", A, Run::Action(act::<PrevTab>)),
        cmd(
            "Rewind Last Prompt",
            Tabs,
            "agent undo edit message back",
            Place::Agent,
            Run::Action(act::<crate::agent_tab::RewindLastPrompt>),
        ),
        cmd(
            "Find in File\u{2026}",
            Tabs,
            "search",
            F,
            Run::Action(act::<Find>),
        ),
        cmd("Find Next", Tabs, "", F, Run::Action(act::<FindNext>)),
        cmd("Find Previous", Tabs, "", F, Run::Action(act::<FindPrev>)),
        cmd(
            "Previous Change",
            Tabs,
            "",
            F,
            Run::Action(act::<PrevChange>),
        ),
        cmd("Next Change", Tabs, "", F, Run::Action(act::<NextChange>)),
        cmd("Fold All", Tabs, "collapse", F, Run::Action(act::<FoldAll>)),
        cmd(
            "Show All Unchanged Lines",
            Tabs,
            "expand",
            F,
            Run::Action(act::<ShowAllUnchanged>),
        ),
        cmd(
            "Unfold All",
            Tabs,
            "expand",
            F,
            Run::Action(act::<UnfoldAll>),
        ),
        cmd("Split Right", Panes, "", A, Run::Action(act::<SplitRight>)),
        cmd("Split Down", Panes, "", A, Run::Action(act::<SplitDown>)),
        cmd("Previous Pane", Panes, "", A, Run::Action(act::<PrevPane>)),
        cmd("Next Pane", Panes, "", A, Run::Action(act::<NextPane>)),
        cmd(
            "Focus Pane Left",
            Panes,
            "",
            A,
            Run::Action(act::<FocusPaneLeft>),
        ),
        cmd(
            "Focus Pane Right",
            Panes,
            "",
            A,
            Run::Action(act::<FocusPaneRight>),
        ),
        cmd(
            "Focus Pane Up",
            Panes,
            "",
            A,
            Run::Action(act::<FocusPaneUp>),
        ),
        cmd(
            "Focus Pane Down",
            Panes,
            "",
            A,
            Run::Action(act::<FocusPaneDown>),
        ),
        cmd(
            "Equalize Panes",
            Panes,
            "",
            A,
            Run::Action(act::<EqualizePanes>),
        ),
        cmd("Copy", Terminal, "", TF, Run::Action(act::<Copy>)),
        cmd("Paste", Terminal, "", T, Run::Action(act::<Paste>)),
        cmd(
            "Scroll Up a Page",
            Terminal,
            "",
            T,
            Run::Action(act::<ScrollPageUp>),
        ),
        cmd(
            "Scroll Down a Page",
            Terminal,
            "",
            T,
            Run::Action(act::<ScrollPageDown>),
        ),
        // Command blocks (M11l): the chosen block, else the newest finished one.
        cmd(
            "Previous Command",
            Terminal,
            "block prompt jump",
            T,
            Run::Action(act::<PrevCommand>),
        ),
        cmd(
            "Next Command",
            Terminal,
            "block prompt jump",
            T,
            Run::Action(act::<NextCommand>),
        ),
        cmd(
            "Copy Command Output",
            Terminal,
            "block copy",
            T,
            Run::Action(act::<CopyCommandOutput>),
        ),
        cmd(
            "Copy Command",
            Terminal,
            "block copy",
            T,
            Run::Action(act::<CopyCommand>),
        ),
        cmd(
            "Copy Command and Output",
            Terminal,
            "block copy",
            T,
            Run::Action(act::<CopyCommandAndOutput>),
        ),
        cmd(
            "Rerun Command",
            Terminal,
            "block run again",
            T,
            Run::Action(act::<RerunCommand>),
        ),
        cmd(
            "Go to Address Field",
            BrowserPages,
            "",
            B,
            Run::Action(act::<FocusAddress>),
        ),
        cmd(
            "Reload Page",
            BrowserPages,
            "",
            B,
            Run::Action(act::<Reload>),
        ),
        cmd("Page Back", BrowserPages, "", B, Run::Action(act::<GoBack>)),
        cmd(
            "Page Forward",
            BrowserPages,
            "",
            B,
            Run::Action(act::<GoForward>),
        ),
        cmd(
            "Zoom Page In",
            BrowserPages,
            "",
            B,
            Run::Action(act::<ZoomIn>),
        ),
        cmd(
            "Zoom Page Out",
            BrowserPages,
            "",
            B,
            Run::Action(act::<ZoomOut>),
        ),
        cmd(
            "Page Actual Size",
            BrowserPages,
            "",
            B,
            Run::Action(act::<ResetZoom>),
        ),
        cmd(
            "Point or Draw a Box",
            BrowserPages,
            "pick element area ask comment",
            B,
            Run::Action(act::<PointAt>),
        ),
        cmd(
            "Toggle Sidebar",
            WindowAndApp,
            "",
            A,
            Run::Action(act::<ToggleSidebar>),
        ),
        cmd(
            "Toggle Right Sidebar",
            WindowAndApp,
            "",
            A,
            Run::Action(act::<ToggleRightSidebar>),
        ),
        cmd(
            "Bigger Text",
            WindowAndApp,
            "font size zoom",
            A,
            Run::Action(act::<Bigger>),
        ),
        cmd(
            "Smaller Text",
            WindowAndApp,
            "font size zoom",
            A,
            Run::Action(act::<Smaller>),
        ),
        cmd(
            "Actual Text Size",
            WindowAndApp,
            "font size zoom",
            A,
            Run::Action(act::<ActualSize>),
        ),
        cmd(
            "Minimize",
            WindowAndApp,
            "",
            A,
            Run::Action(act::<Minimize>),
        ),
        cmd("Zoom Window", WindowAndApp, "", A, Run::Action(act::<Zoom>)),
        cmd("Hide fuxx", WindowAndApp, "", A, Run::Action(act::<Hide>)),
        cmd(
            "Preferences\u{2026}",
            WindowAndApp,
            "settings",
            A,
            Run::Action(act::<OpenPreferences>),
        ),
        cmd(
            "Keyboard Shortcuts",
            WindowAndApp,
            "keys help",
            A,
            Run::Action(act::<ShowShortcuts>),
        ),
        cmd(
            "fuxx Command Reference",
            WindowAndApp,
            "cli help",
            A,
            Run::Action(act::<ShowCommands>),
        ),
        cmd(
            "Notifications Status\u{2026}",
            WindowAndApp,
            "",
            A,
            Run::Action(act::<ShowNotificationStatus>),
        ),
        cmd(
            "Welcome to fuxx",
            WindowAndApp,
            "first run start agent folder intro",
            A,
            Run::Action(act::<ShowWelcome>),
        ),
        cmd(
            "Show Tips Card",
            WindowAndApp,
            "welcome tips",
            A,
            Run::Action(act::<ShowWelcomeTips>),
        ),
        cmd(
            "Report an Issue\u{2026}",
            WindowAndApp,
            "bug",
            A,
            Run::Action(act::<ReportIssue>),
        ),
        cmd(
            "Show Logs",
            WindowAndApp,
            "",
            A,
            Run::Action(act::<ShowLogs>),
        ),
        cmd(
            "Check for Updates\u{2026}",
            WindowAndApp,
            "",
            A,
            Run::Action(act::<CheckForUpdates>),
        ),
        cmd("Quit fuxx", WindowAndApp, "", A, Run::Action(act::<Quit>)),
        cmd(
            "Quit fuxx and End All Sessions",
            WindowAndApp,
            "",
            P,
            Run::Action(act::<QuitAndEndSessions>),
        ),
    ]
};

/// Bound or menu actions left out of the palette on purpose: ⌘1–⌘9 (the workspaces are rows of
/// their own), each preset's key (a `Start` row per preset instead), the palette's own keys, and
/// Cut and Select All (nothing in fuxx's window answers them).
#[cfg(test)] // the parity test's
pub const NOT_IN_PALETTE: &[&str] = &[
    "workspace::SelectSession1",
    "workspace::SelectSession2",
    "workspace::SelectSession3",
    "workspace::SelectSession4",
    "workspace::SelectSession5",
    "workspace::SelectSession6",
    "workspace::SelectSession7",
    "workspace::SelectSession8",
    "workspace::SelectSession9",
    "workspace::LaunchPreset1",
    "workspace::LaunchPreset2",
    "workspace::LaunchPreset3",
    "workspace::LaunchPreset4",
    "workspace::LaunchPreset5",
    "workspace::LaunchPreset6",
    "workspace::LaunchPreset7",
    "workspace::LaunchPreset8",
    "workspace::LaunchPreset9",
    "workspace::OpenSwitcher",
    "workspace::OpenPalette",
    "edit::Cut",
    "edit::SelectAll",
    // M11ah: the keys fold where the current line is; the palette has Fold All / Unfold All.
    "file_tab::FoldHere",
    "file_tab::UnfoldHere",
    // M11ar: they step through an agent tab's pills; the pills are the way in.
    "agent_tab::PrevLane",
    "agent_tab::NextLane",
    // The agent activity chore: ⌥↑ in the box puts the keyboard on the latest busy step's
    // tracks; the palette has the keyboard then, so it would move nothing.
    "agent_tab::FocusTracks",
    // The 2026-11-24 chores: ⌥⌘P opens the plan over the box; the burger tab is the way in.
    "agent_tab::TogglePlan",
    // ⇧Tab moves an agent tab to its next mode; the mode chip is the way in.
    "agent_tab::CycleMode",
    // Batch 3, chore 4: ⇧F10 opens the focused surface's right-click menu where you are; the
    // palette has the focus then, so it would open nowhere.
    "context_menu::ShowMenu",
    // The agent box's own keys (chores after M11ar): they act on the box's text.
    "composer::TakeSuggestion",
    "agent_tab::HistoryUp",
    "agent_tab::HistoryDown",
    // Batch 3, chore 2: the rewind pick's keys (Esc Esc in the box is the way in).
    "agent_tab::PickUp",
    "agent_tab::PickDown",
    "agent_tab::PickRewind",
    "agent_tab::PickFork",
    "agent_tab::PickCopy",
    "agent_tab::PickLeave",
];

/// One New ⟨Label⟩ Tab row per agent provider as palette rows, right after New Browser Tab;
/// none when the focused pane's workspace is on another host (`local` false: agent tabs run on
/// this Mac only).
/// The name of the palette's "Answer Waiting Question" (batch 3, chore 8).
pub const ANSWER_WAITING: &str = "Answer Waiting Question";

/// "Answer Waiting Question" is listed only while a question waits (the lead designer).
pub fn keep_answer_row(rows: &mut Vec<ActionRow>, waiting: bool) {
    if !waiting {
        rows.retain(|r| r.name != ANSWER_WAITING);
    }
}

pub fn add_agent_rows(rows: &mut Vec<ActionRow>, local: bool) {
    if !local {
        return;
    }
    let at = rows
        .iter()
        .position(|r| r.name == "New Browser Tab")
        .map_or(rows.len(), |i| i + 1);
    let agents: Vec<ActionRow> = fuxx_agent::providers::all()
        .iter()
        .map(|p| {
            let info = p.info();
            action_row(
                Key::NewAgent(info.name),
                format!("New {} Tab", info.label),
                ShortcutGroup::Tabs,
                "agent chat",
                None,
            )
        })
        .collect();
    rows.splice(at..at, agents);
}

/// One action as the palette lists it: `rest` is what a loose match searches (its keywords, its
/// group's label and its keys).
#[derive(Clone, Debug, PartialEq)]
pub struct ActionRow {
    pub key: Key,
    pub name: String,
    pub group: ShortcutGroup,
    pub keys: Option<String>,
    pub rest: String,
}

/// The actions that apply where the focus is, in table order, each agent preset's `Start` row
/// right after `Open Browser…`, keys from `pairs` (the binding table).
pub fn action_rows(
    focused: Focused,
    persistent: bool,
    in_repo: bool,
    presets: &[String],
    pairs: &[(String, String)],
) -> Vec<ActionRow> {
    let mut rows = Vec::new();
    for c in COMMANDS {
        if !applies(c.place, focused, persistent, in_repo) {
            continue;
        }
        let keys = match c.run {
            Run::Action(make) => keys_for(pairs, make().name()),
            Run::NewBrowserTab => None,
        };
        rows.push(action_row(
            Key::Action(c.name),
            c.name.to_string(),
            c.group,
            c.keywords,
            keys,
        ));
        if c.name == OPEN_BROWSER {
            // Only the first nine presets have a key (⌃⌘1…⌃⌘9), and so a row.
            for (n, preset) in presets.iter().take(9).enumerate() {
                let keys = keys_for(pairs, &format!("workspace::LaunchPreset{}", n + 1));
                rows.push(action_row(
                    Key::Preset(n),
                    format!("Start {preset}"),
                    ShortcutGroup::Workspaces,
                    "agent preset",
                    keys,
                ));
            }
        }
    }
    rows
}

fn action_row(
    key: Key,
    name: String,
    group: ShortcutGroup,
    keywords: &str,
    keys: Option<String>,
) -> ActionRow {
    let rest = [keywords, group.label(), keys.as_deref().unwrap_or("")]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    ActionRow {
        key,
        name,
        group,
        keys,
        rest,
    }
}

pub const NOTHING: &str = "Nothing matches";
pub const LISTING: &str = "Listing files\u{2026}";
pub const SSH_NOTE: &str = "Files aren't searched for SSH terminals.";
pub const NO_FOLDER: &str = "No terminal folder to search.";
pub const FAILED: &str = "Files couldn't be listed.";
pub const CAPPED: &str = "Only the first 50,000 files are searched.";
/// The same, for a folder that isn't a repo (its walk is bounded sooner).
pub const CAPPED_WALK: &str = "Only part of this folder is searched.";
pub const HINT: &str =
    "Enter open \u{b7} \u{2191}\u{2193} choose \u{b7} Tab scope \u{b7} Esc close";
/// The most rows a section shows on All before its `… more` row.
pub const SECTION_CAP: usize = 5;
/// The most files the Files scope lists.
pub const FILE_RESULTS: usize = 200;

/// A file that matched the query: its path from the root, the matched chars, its score.
#[derive(Clone, Debug, PartialEq)]
pub struct FileHit {
    pub rel: String,
    pub positions: Vec<usize>,
    pub score: i32,
}

/// What the palette has of the files: a note in their place, a first listing running, a failed
/// one, or the ranked hits for the query (`total` matched; `capped`: the listing was cut short).
pub enum Files<'a> {
    Note(&'static str),
    Listing,
    Failed,
    Ready {
        root: &'a Path,
        root_name: &'a str,
        hits: &'a [FileHit],
        total: usize,
        capped: bool,
        /// The listing came from the walk (not git): a cut-short one says so differently.
        walked: bool,
    },
}

/// One line of the list. Items and `More` are selectable; headings and notes are not.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Header(String),
    Item { key: Key, positions: Vec<usize> },
    More { kind: Kind, count: usize },
    Note(String),
}

/// What `compose` lists from. `scope` and `query` have been through `parse_query`; the
/// workspaces are in display order (so `#n` is a workspace's place + 1). `valid` says whether a
/// Recent key still stands for something (it filters Recent only).
pub struct Sources<'a> {
    pub scope: Scope,
    pub query: &'a str,
    pub workspaces: &'a [Entry],
    pub actions: &'a [ActionRow],
    pub settings: &'a [PaletteSetting],
    pub files: Files<'a>,
    pub recent: &'a Recent,
    pub valid: &'a dyn Fn(&Key) -> bool,
}

/// One matching item before it becomes a line: `order` is its place in its kind's own order.
struct Found {
    key: Key,
    positions: Vec<usize>,
    score: i32,
    order: usize,
}

impl Found {
    fn line(self) -> Line {
        Line::Item {
            key: self.key,
            positions: self.positions,
        }
    }
}

/// How `query` matches an item: by its main text (fuzzy, highlighted); else loosely, every word
/// somewhere in the main text or `rest`, or the query typed as keys found in `keys` (`LOOSE`).
fn match_item(
    query: &str,
    main: &str,
    rest: &[&str],
    keys: Option<&str>,
) -> Option<(i32, Vec<usize>)> {
    if let Some(m) = fuzzy(query, main) {
        return Some((m.score, m.positions));
    }
    let mut texts = vec![main];
    texts.extend_from_slice(rest);
    let typed_keys = || {
        let typed = key_label(&query.split_whitespace().collect::<Vec<_>>().join("-"));
        keys.is_some_and(|k| Needle::new(&typed).in_text(k))
    };
    (loose(query, &texts) || typed_keys()).then(|| (LOOSE, Vec::new()))
}

/// Score first; while typing, recently picked next (newest first); then the kind's own order.
fn rank(found: &mut [Found], recent: Option<&Recent>) {
    found.sort_by_key(|f| {
        let picked = recent.and_then(|r| r.rank(&f.key)).unwrap_or(usize::MAX);
        (Reverse(f.score), picked, f.order)
    });
}

/// The workspaces that match, in urgency order: a workspace's number (`3`, `#3`) puts it first.
fn find_workspaces(s: &Sources) -> Vec<Found> {
    let facts: Vec<_> = s.workspaces.iter().map(|e| (e.status, e.since)).collect();
    let typed = s.query.trim();
    let number = typed.strip_prefix('#').unwrap_or(typed);
    urgency_order(&facts)
        .into_iter()
        .enumerate()
        .filter_map(|(order, i)| {
            let e = &s.workspaces[i];
            let (score, positions) = if !typed.is_empty() && number == (i + 1).to_string() {
                (NUMBER, Vec::new())
            } else {
                let rest: Vec<&str> = [e.group.as_deref(), e.question.as_deref()]
                    .into_iter()
                    .flatten()
                    .collect();
                match_item(s.query, &e.label, &rest, None)?
            };
            Some(Found {
                key: Key::Workspace(e.id),
                positions,
                score,
                order,
            })
        })
        .collect()
}

fn find_actions(s: &Sources) -> Vec<Found> {
    s.actions
        .iter()
        .enumerate()
        .filter_map(|(order, row)| {
            let (score, positions) =
                match_item(s.query, &row.name, &[&row.rest], row.keys.as_deref())?;
            Some(Found {
                key: row.key.clone(),
                positions,
                score,
                order,
            })
        })
        .collect()
}

fn find_settings(s: &Sources) -> Vec<Found> {
    s.settings
        .iter()
        .enumerate()
        .filter_map(|(order, setting)| {
            let mut rest = vec![setting.section.title()];
            rest.extend(&setting.keywords);
            let (score, positions) = match_item(s.query, setting.name, &rest, None)?;
            Some(Found {
                key: Key::Setting(setting.name),
                positions,
                score,
                order,
            })
        })
        .collect()
}

/// The files' hits as found items, keyed by their full path, in the ranking's order.
fn find_files(root: &Path, hits: &[FileHit]) -> Vec<Found> {
    hits.iter()
        .enumerate()
        .map(|(order, hit)| Found {
            key: Key::File(root.join(&hit.rel)),
            positions: hit.positions.clone(),
            score: hit.score,
            order,
        })
        .collect()
}

/// Up to `RECENT_SHOWN` Recent keys (of `kind`, or any) still valid and still in the sources (a
/// file's by `valid` alone: the hits are there only while typing).
fn recent_shown(s: &Sources, kind: Option<Kind>) -> Vec<Key> {
    let present = |key: &Key| match key {
        Key::Workspace(id) => s.workspaces.iter().any(|e| e.id == *id),
        Key::Action(_) | Key::Preset(_) | Key::NewAgent(_) => {
            s.actions.iter().any(|r| r.key == *key)
        }
        Key::Setting(name) => s.settings.iter().any(|x| x.name == *name),
        Key::File(_) => true,
        Key::More(_) => false,
    };
    s.recent
        .iter()
        .filter(|k| kind.is_none_or(|kind| k.kind() == kind))
        .filter(|k| (s.valid)(k) && present(k))
        .take(RECENT_SHOWN)
        .cloned()
        .collect()
}

fn item_line(key: Key) -> Line {
    Line::Item {
        key,
        positions: Vec::new(),
    }
}

fn push_recent(lines: &mut Vec<Line>, recent: &[Key]) {
    if !recent.is_empty() {
        lines.push(Line::Header("Recent".into()));
        lines.extend(recent.iter().cloned().map(item_line));
    }
}

/// A section on All: its heading, at most `SECTION_CAP` items, then `… N more` (`total`: how many
/// matched, the files' count past the hits included).
fn push_capped(lines: &mut Vec<Line>, title: String, kind: Kind, found: Vec<Found>, total: usize) {
    if found.is_empty() {
        return;
    }
    lines.push(Line::Header(title));
    let shown = found.len().min(SECTION_CAP);
    lines.extend(found.into_iter().take(SECTION_CAP).map(Found::line));
    if total > shown {
        lines.push(Line::More {
            kind,
            count: total - shown,
        });
    }
}

fn kind_title(kind: Kind, root_name: &str) -> String {
    match kind {
        Kind::Workspace => "Workspaces".into(),
        Kind::Action => "Actions".into(),
        Kind::File => format!("Files in {root_name}"),
        Kind::Setting => "Settings".into(),
    }
}

/// The list's lines for the sources and the query (the plan's Global Constraints, Lists).
pub fn compose(s: &Sources) -> Vec<Line> {
    let typing = !s.query.trim().is_empty();
    match (s.scope.kind(), typing) {
        (None, false) => compose_all_empty(s),
        (None, true) => compose_all_typed(s),
        (Some(kind), false) => compose_kind_empty(s, kind),
        (Some(kind), true) => compose_kind_typed(s, kind),
    }
}

/// Nothing typed on All: Recent, then Workspaces and Actions, each capped, Recent's items left
/// out of them.
fn compose_all_empty(s: &Sources) -> Vec<Line> {
    let recent = recent_shown(s, None);
    let mut lines = Vec::new();
    push_recent(&mut lines, &recent);
    for (kind, mut found) in [
        (Kind::Workspace, find_workspaces(s)),
        (Kind::Action, find_actions(s)),
    ] {
        found.retain(|f| !recent.contains(&f.key));
        rank(&mut found, None);
        let total = found.len();
        push_capped(&mut lines, kind_title(kind, ""), kind, found, total);
    }
    lines
}

/// Typing on All: a capped section per kind that matched, the best match's section first (ties:
/// Workspaces, Actions, Files, Settings). Files only once there are hits, the cap note after.
fn compose_all_typed(s: &Sources) -> Vec<Line> {
    let mut sections: Vec<(Kind, Vec<Found>, usize)> = Vec::new();
    for kind in [Kind::Workspace, Kind::Action, Kind::File, Kind::Setting] {
        let (mut found, total) = match (kind, &s.files) {
            (Kind::Workspace, _) => (find_workspaces(s), 0),
            (Kind::Action, _) => (find_actions(s), 0),
            (Kind::Setting, _) => (find_settings(s), 0),
            (
                Kind::File,
                Files::Ready {
                    root, hits, total, ..
                },
            ) => (find_files(root, hits), *total),
            (Kind::File, _) => continue,
        };
        if found.is_empty() {
            continue;
        }
        rank(&mut found, Some(s.recent));
        let total = total.max(found.len());
        sections.push((kind, found, total));
    }
    // A stable sort keeps the tie order above.
    sections.sort_by_key(|(_, found, _)| Reverse(found[0].score));
    let (root_name, capped) = match s.files {
        Files::Ready {
            root_name, capped, ..
        } => (root_name, capped),
        _ => ("", false),
    };
    let mut lines = Vec::new();
    for (kind, found, total) in sections {
        push_capped(&mut lines, kind_title(kind, root_name), kind, found, total);
        if kind == Kind::File && capped {
            lines.push(cap_note(walked(&s.files)));
        }
    }
    lines
}

/// Nothing typed on a narrowed scope: Recent of that kind, then all of it (Workspaces by
/// urgency, Actions under their groups, Settings under their sections), or the files' note.
/// Workspaces (what ⌘P opens on) has no Recent: it is exactly the old ⌘P list.
fn compose_kind_empty(s: &Sources, kind: Kind) -> Vec<Line> {
    let recent = match kind {
        Kind::Workspace => Vec::new(),
        _ => recent_shown(s, Some(kind)),
    };
    let mut lines = Vec::new();
    push_recent(&mut lines, &recent);
    match kind {
        Kind::Workspace => {
            let mut found = find_workspaces(s);
            found.retain(|f| !recent.contains(&f.key));
            if !found.is_empty() {
                lines.push(Line::Header(kind_title(kind, "")));
                lines.extend(found.into_iter().map(Found::line));
            }
        }
        Kind::Action => {
            let mut rows: Vec<&ActionRow> = s
                .actions
                .iter()
                .filter(|r| !recent.contains(&r.key))
                .collect();
            rows.sort_by_key(|r| r.group);
            push_grouped(
                &mut lines,
                rows.iter().map(|r| (r.group.label(), r.key.clone())),
            );
        }
        Kind::Setting => {
            let mut settings: Vec<&PaletteSetting> = s
                .settings
                .iter()
                .filter(|x| !recent.contains(&Key::Setting(x.name)))
                .collect();
            settings.sort_by_key(|x| Section::ALL.iter().position(|&sec| sec == x.section));
            push_grouped(
                &mut lines,
                settings
                    .iter()
                    .map(|x| (x.section.title(), Key::Setting(x.name))),
            );
        }
        Kind::File => match s.files {
            Files::Ready {
                root_name, capped, ..
            } => {
                lines.push(Line::Note(format!("Type to search files in {root_name}")));
                if capped {
                    lines.push(cap_note(walked(&s.files)));
                }
            }
            _ => lines.extend(files_note(&s.files)),
        },
    }
    lines
}

/// The items, with a heading each time their heading changes.
fn push_grouped(lines: &mut Vec<Line>, items: impl Iterator<Item = (&'static str, Key)>) {
    let mut heading = None;
    for (title, key) in items {
        if heading != Some(title) {
            lines.push(Line::Header(title.into()));
            heading = Some(title);
        }
        lines.push(item_line(key));
    }
}

/// What the Files scope says when there is nothing to rank.
fn files_note(files: &Files) -> Option<Line> {
    let note = match files {
        Files::Note(note) => note,
        Files::Listing => LISTING,
        Files::Failed => FAILED,
        Files::Ready { .. } => return None,
    };
    Some(Line::Note(note.to_string()))
}

/// Typing on a narrowed scope: every match under the kind's heading (files: the best
/// `FILE_RESULTS`, then how many more, then the cap note), or the files' note.
fn compose_kind_typed(s: &Sources, kind: Kind) -> Vec<Line> {
    let (mut found, root_name, total, capped) = match (kind, &s.files) {
        (Kind::Workspace, _) => (find_workspaces(s), "", 0, false),
        (Kind::Action, _) => (find_actions(s), "", 0, false),
        (Kind::Setting, _) => (find_settings(s), "", 0, false),
        (
            Kind::File,
            Files::Ready {
                root,
                root_name,
                hits,
                total,
                capped,
                ..
            },
        ) => (find_files(root, hits), *root_name, *total, *capped),
        (Kind::File, files) => return files_note(files).into_iter().collect(),
    };
    if found.is_empty() {
        // A capped listing explains a miss: the file may be past the cap.
        return if capped {
            vec![cap_note(walked(&s.files))]
        } else {
            Vec::new()
        };
    }
    rank(&mut found, Some(s.recent));
    if kind == Kind::File {
        found.truncate(FILE_RESULTS);
    }
    let shown = found.len();
    let mut lines = vec![Line::Header(kind_title(kind, root_name))];
    lines.extend(found.into_iter().map(Found::line));
    if total > shown {
        lines.push(Line::Note(more_label(Kind::File, total - shown)));
    }
    if capped {
        lines.push(cap_note(walked(&s.files)));
    }
    lines
}

/// Whether the files listed came from the walk (not git).
fn walked(files: &Files) -> bool {
    matches!(files, Files::Ready { walked: true, .. })
}

/// The note under a listing that was cut short: the walk's (outside a repo) or git's cap.
fn cap_note(walked: bool) -> Line {
    Line::Note(if walked { CAPPED_WALK } else { CAPPED }.into())
}

/// The places in `lines` of the rows that can be chosen (items and `… more`).
pub fn selectable(lines: &[Line]) -> Vec<usize> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| matches!(line, Line::Item { .. } | Line::More { .. }))
        .map(|(i, _)| i)
        .collect()
}

/// `… 3 more workspaces`; `… 1 more file`.
pub fn more_label(kind: Kind, n: usize) -> String {
    let noun = match kind {
        Kind::Workspace => "workspace",
        Kind::Action => "action",
        Kind::File => "file",
        Kind::Setting => "setting",
    };
    let plural = if n == 1 { "" } else { "s" };
    format!("\u{2026} {n} more {noun}{plural}")
}

#[cfg(test)]
#[path = "palette_items_tests.rs"]
mod tests;
