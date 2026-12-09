//! Workspaces → panes → tabs (M11b): the sidebar lists workspaces, a workspace is a split layout
//! of panes, a pane holds an ordered row of terminal, browser and (M11g) file tabs. Every rule lives here
//! (new, split, add tab, close-last cascades, move, select, roll-up, pinned order, ⌘1–⌘9, the
//! saved shape and the loader for older files). Pure and GPUI-free, so the rules are unit-tested.

use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::accounts::AccountId;
use crate::groups;
use crate::restore::SavedState;
use crate::split_tree::{self, Axis, Node};
use crate::status::Status;
use crate::tab_color::{self, TabColor};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkspaceId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub u64);

/// What a tab shows: a terminal (by its scripting id, `sN`), a web page, or a file, read-only
/// (M11g).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabKind {
    Terminal(u64),
    Browser {
        url: Option<String>,
    },
    File {
        path: PathBuf,
        mode: FileMode,
    },
    /// M11aa: an agent conversation. Not a terminal: no session, no scripting id.
    Agent {
        provider: String,
        cwd: PathBuf,
        conversation: Option<String>,
        mode: Option<String>,
        title: Option<String>,
        /// The model and effort chosen for the conversation (M11ak); None: the agent's own.
        model: Option<String>,
        effort: Option<String>,
    },
}

/// How a file tab shows its file: as it is (with change bars), or as a diff against the last
/// commit (M11h: Files opens `Plain`, Changes `Diff`; the toolbar toggles it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileMode {
    #[default]
    Plain,
    Diff,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub id: TabId,
    pub kind: TabKind,
}

/// One pane: its tabs in tab-bar order (never empty) and the one it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    pub id: PaneId,
    pub tabs: Vec<Tab>,
    pub active: TabId,
}

/// Where a sidebar drag put a workspace, when not in its own folder's (or host's) group
/// (2026-11-10, your call: "I also cannot drop to outside folder… from folder workspace to
/// another folder workspace").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Placed {
    /// With the ungrouped rows, above every group.
    Ungrouped,
    /// In this folder's group.
    Folder(PathBuf),
    /// In this SSH host's group.
    Host(String),
}

/// The group a workspace shows in: where it was put (`placed`), else its own (`own`).
pub fn shown_group(
    placed: Option<&Placed>,
    own: Option<groups::GroupKey>,
) -> Option<groups::GroupKey> {
    match placed {
        None => own,
        Some(Placed::Ungrouped) => None,
        Some(Placed::Folder(path)) => Some(groups::GroupKey::Folder(path.clone())),
        Some(Placed::Host(host)) => Some(groups::GroupKey::Host(host.clone())),
    }
}

/// A workspace's own group (the 2026-11-24 chores: "the workspace is out of that folder"): its
/// first terminal's, else the folder (or host) it remembers (`Workspace::home`), so a workspace
/// left with only an agent, browser or file tab stays in its folder.
pub fn own_group(
    terminal: Option<groups::GroupKey>,
    home: Option<&Placed>,
) -> Option<groups::GroupKey> {
    terminal.or_else(|| match home? {
        Placed::Folder(path) => Some(groups::GroupKey::Folder(path.clone())),
        Placed::Host(host) => Some(groups::GroupKey::Host(host.clone())),
        Placed::Ungrouped => None,
    })
}

/// The folder a new tab in a workspace starts in: the shown terminal's, else the workspace's
/// remembered folder.
pub fn new_tab_folder(terminal: Option<PathBuf>, home: Option<&Placed>) -> Option<PathBuf> {
    terminal.or_else(|| match home? {
        Placed::Folder(path) => Some(path.clone()),
        Placed::Host(_) | Placed::Ungrouped => None,
    })
}

/// What a drop into group `target` (none: out of every group) records for a workspace whose
/// own group is `own`: nothing when that is its own group.
pub fn placed_for(
    target: Option<&groups::GroupKey>,
    own: Option<&groups::GroupKey>,
) -> Option<Placed> {
    if target == own {
        return None;
    }
    Some(match target {
        None => Placed::Ungrouped,
        Some(groups::GroupKey::Folder(path)) => Placed::Folder(path.clone()),
        Some(groups::GroupKey::Host(host)) => Placed::Host(host.clone()),
    })
}

/// One sidebar row: a split layout of panes (never empty) and the pane with the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub id: WorkspaceId,
    /// Your name for it; none: the caller names it after its first terminal.
    pub name: Option<String>,
    pub color: Option<TabColor>,
    pub pinned: bool,
    /// Where a sidebar drag put it: none, its own folder's (or host's) group; else out of every
    /// group, or in another one (2026-11-10, your call).
    pub placed: Option<Placed>,
    /// The folder (or host) it was made in, remembered whatever tabs it holds (the 2026-11-24
    /// chores); none from a save older than it (its terminal says then).
    pub home: Option<Placed>,
    pub layout: Node<PaneId>,
    /// In no particular order; the layout's reading order is the panes' order.
    pub panes: Vec<Pane>,
    pub focused: PaneId,
}

/// Where a new tab went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opened {
    pub workspace: WorkspaceId,
    pub pane: PaneId,
    pub tab: TabId,
}

/// What an op ended, so the caller can drop the views: the tabs (with what they showed), and
/// the panes and workspaces that closed because they were left empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Closed {
    pub tabs: Vec<Tab>,
    pub panes: Vec<PaneId>,
    pub workspaces: Vec<WorkspaceId>,
}

/// Where a dragged tab is dropped (M11b Task 7): in a pane's tab bar, at a gap between its tabs
/// (0: before the first; the bar's length: after the last), or on a workspace's sidebar row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabDrop {
    Bar { pane: PaneId, gap: usize },
    Workspace(WorkspaceId),
}

/// The workspaces in sidebar order, which one is focused, and the next id to hand out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    workspaces: Vec<Workspace>,
    focused: Option<WorkspaceId>,
    next_id: u64,
    /// The panes' preview tabs (M11t): at most one per pane, a file tab a single click shows
    /// and the next single click shows another file in. Not saved.
    previews: Vec<TabId>,
    /// The file tabs showing their Markdown rendered (M11ac: Preview on). Saved with each tab.
    md_previews: Vec<TabId>,
    /// M11ah: the file tabs showing their diff side by side. Saved with each tab.
    side_by_sides: Vec<TabId>,
    /// The agent tabs whose classic view runs in a background-service terminal: that
    /// session's id (R13). Saved with each tab.
    agent_classics: Vec<(TabId, u64)>,
    /// M11aw: the account each agent tab started on (System included). Saved with each tab.
    agent_accounts: Vec<(TabId, AccountId)>,
}

/// The saved-file version that holds workspaces (version 1 held sessions and their layouts).
pub const SAVED_VERSION: u32 = 2;

/// One workspace as saved. Its layout's leaves are the panes themselves, in reading order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedWorkspace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "tab_color::lenient"
    )]
    pub color: Option<TabColor>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed: Option<Placed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<Placed>,
    pub layout: Node<SavedPane>,
    /// The focused pane, by its place in reading order.
    #[serde(default)]
    pub focused: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedPane {
    pub tabs: Vec<SavedTab>,
    /// The tab it shows, by its place in `tabs`.
    #[serde(default)]
    pub active: usize,
}

/// A terminal tab names its saved session (an index into the file's `sessions`); a browser tab
/// keeps its page; a file tab its file and how it shows it (none saved: `Plain`). Files from
/// before file tabs have none, so the version stays 2.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SavedTab {
    Terminal {
        session: usize,
    },
    Browser {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
    File {
        path: PathBuf,
        #[serde(default)]
        mode: FileMode,
        /// M11ac: a Markdown file shown rendered (its Preview on). Off when missing, and not
        /// written when off, so older files load and the file reads as before.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        preview: bool,
        /// M11ah: a diff shown side by side. Off when missing, and not written when off.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        side_by_side: bool,
    },
    /// M11aa: an agent tab keeps its provider, folder and (once it has one) conversation.
    Agent {
        provider: String,
        cwd: PathBuf,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        conversation: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<String>,
        /// The background service's id of the terminal its classic view opened in (R13): after a
        /// restart its check counts on that terminal while it lives. Not written without one, so
        /// older files load and the file reads as before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        classic: Option<u64>,
        /// M11aw: the account it runs on; a file from before reads as System.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<AccountId>,
    },
}

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    /// In sidebar order (pinned ones are not moved up here; see `display_order`).
    pub fn workspaces(&self) -> &[Workspace] {
        &self.workspaces
    }

    pub fn workspace(&self, id: WorkspaceId) -> Option<&Workspace> {
        self.workspaces.iter().find(|w| w.id == id)
    }

    pub fn pane(&self, id: PaneId) -> Option<&Pane> {
        self.panes().find(|p| p.id == id)
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.panes().flat_map(|p| &p.tabs).find(|t| t.id == id)
    }

    /// The workspace and pane that hold `tab`.
    pub fn locate(&self, tab: TabId) -> Option<(WorkspaceId, PaneId)> {
        self.workspaces.iter().find_map(|w| {
            w.panes
                .iter()
                .find(|p| p.tabs.iter().any(|t| t.id == tab))
                .map(|p| (w.id, p.id))
        })
    }

    /// The tab showing terminal `sN`.
    pub fn terminal_tab(&self, terminal: u64) -> Option<TabId> {
        self.panes()
            .flat_map(|p| &p.tabs)
            .find(|t| t.kind == TabKind::Terminal(terminal))
            .map(|t| t.id)
    }

    /// A workspace's terminals: panes in reading order, tabs in tab-bar order.
    pub fn terminals(&self, workspace: WorkspaceId) -> Vec<u64> {
        let Some(w) = self.workspace(workspace) else {
            return Vec::new();
        };
        w.layout
            .leaves()
            .into_iter()
            .filter_map(|id| w.pane(id))
            .flat_map(|p| &p.tabs)
            .filter_map(|t| match t.kind {
                TabKind::Terminal(id) => Some(id),
                TabKind::Browser { .. } | TabKind::File { .. } | TabKind::Agent { .. } => None,
            })
            .collect()
    }

    /// A workspace's agent tabs: panes in reading order, tabs in tab-bar order.
    pub fn agent_tabs(&self, workspace: WorkspaceId) -> Vec<TabId> {
        let Some(w) = self.workspace(workspace) else {
            return Vec::new();
        };
        w.layout
            .leaves()
            .into_iter()
            .filter_map(|id| w.pane(id))
            .flat_map(|p| &p.tabs)
            .filter(|t| matches!(t.kind, TabKind::Agent { .. }))
            .map(|t| t.id)
            .collect()
    }

    /// Every tab of a workspace, browser and file tabs too: panes in reading order, tabs in tab-bar
    /// order.
    pub fn tabs_of(&self, workspace: WorkspaceId) -> Vec<TabId> {
        let Some(w) = self.workspace(workspace) else {
            return Vec::new();
        };
        w.layout
            .leaves()
            .into_iter()
            .filter_map(|id| w.pane(id))
            .flat_map(|p| p.tabs.iter().map(|t| t.id))
            .collect()
    }

    pub fn focused_workspace(&self) -> Option<WorkspaceId> {
        self.focused
    }

    /// The focused workspace's focused pane.
    pub fn focused_pane(&self) -> Option<PaneId> {
        self.focused
            .and_then(|id| self.workspace(id))
            .map(|w| w.focused)
    }

    /// The tab the focused pane shows.
    pub fn focused_tab(&self) -> Option<TabId> {
        self.focused_pane()
            .and_then(|id| self.pane(id))
            .map(|p| p.active)
    }

    /// The sidebar's order: pinned workspaces first, then the rest, each in sidebar order.
    /// Pinning moves nothing in the sidebar order, so unpinning puts a workspace back.
    pub fn display_order(&self) -> Vec<WorkspaceId> {
        let pinned = self.workspaces.iter().filter(|w| w.pinned);
        let rest = self.workspaces.iter().filter(|w| !w.pinned);
        pinned.chain(rest).map(|w| w.id).collect()
    }

    /// The workspace ⌘`digit` selects.
    pub fn by_shortcut(&self, digit: u8) -> Option<WorkspaceId> {
        if !(1..=9).contains(&digit) {
            return None;
        }
        self.display_order().get(digit as usize - 1).copied()
    }

    /// A new workspace at `at` in sidebar order (clamped): one pane, one tab; it gets the focus.
    /// None (nothing changes) when `kind` is a terminal another tab already shows.
    pub fn new_workspace(&mut self, at: usize, kind: TabKind) -> Option<Opened> {
        if self.shown_elsewhere(&kind, None) {
            return None;
        }
        let workspace = WorkspaceId(self.next());
        let pane = self.new_pane(kind);
        let opened = Opened {
            workspace,
            pane: pane.id,
            tab: pane.active,
        };
        let at = at.min(self.workspaces.len());
        self.workspaces.insert(
            at,
            Workspace {
                id: workspace,
                name: None,
                color: None,
                pinned: false,
                placed: None,
                home: None,
                layout: Node::Leaf(pane.id),
                panes: vec![pane],
                focused: opened.pane,
            },
        );
        self.focused = Some(workspace);
        Some(opened)
    }

    /// A new pane with one tab beside `pane`: right of it (`Row`) or under it (`Column`). It
    /// gets the focus. None when `pane` is unknown or the terminal is already shown.
    pub fn split(&mut self, pane: PaneId, axis: Axis, kind: TabKind) -> Option<Opened> {
        let w = self.index_of_pane(pane)?;
        if self.shown_elsewhere(&kind, None) {
            return None;
        }
        let new = self.new_pane(kind);
        let opened = Opened {
            workspace: self.workspaces[w].id,
            pane: new.id,
            tab: new.active,
        };
        let ws = &mut self.workspaces[w];
        ws.layout.split(pane, new.id, axis);
        ws.panes.push(new);
        ws.focused = opened.pane;
        self.focused = Some(opened.workspace);
        Some(opened)
    }

    /// A new tab at the end of `pane`'s bar; it gets the focus. None as for `split`.
    pub fn add_tab(&mut self, pane: PaneId, kind: TabKind) -> Option<Opened> {
        let w = self.index_of_pane(pane)?;
        if self.shown_elsewhere(&kind, None) {
            return None;
        }
        let tab = TabId(self.next());
        let ws = &mut self.workspaces[w];
        let p = ws.pane_mut(pane)?;
        p.tabs.push(Tab { id: tab, kind });
        p.active = tab;
        ws.focused = pane;
        self.focused = Some(ws.id);
        Some(Opened {
            workspace: ws.id,
            pane,
            tab,
        })
    }

    /// Open file `path` in `pane` in `mode`: the pane's tab that already shows it (in either
    /// mode), now in `mode`, else a new tab at the end of its bar. Either way it is shown and
    /// gets the focus. None when `pane` is unknown.
    pub fn open_file(&mut self, pane: PaneId, path: PathBuf, mode: FileMode) -> Option<Opened> {
        let w = self.index_of_pane(pane)?;
        let ws = &self.workspaces[w];
        let found = ws
            .pane(pane)?
            .tabs
            .iter()
            .find(|t| matches!(&t.kind, TabKind::File { path: p, .. } if *p == path));
        let Some(tab) = found else {
            return self.add_tab(pane, TabKind::File { path, mode });
        };
        let opened = Opened {
            workspace: ws.id,
            pane,
            tab: tab.id,
        };
        // Opened for good (a double click on what a single click previewed): kept.
        self.pin(opened.tab);
        self.set_file_mode(opened.tab, mode);
        self.select_tab(opened.tab);
        Some(opened)
    }

    /// Preview file `path` in `pane` in `mode` (M11t: a single click): the pane's tab that
    /// already shows it is selected (a kept one stays kept); else the pane's preview tab shows
    /// it instead; else a new tab at the end of its bar becomes the pane's preview. None when
    /// `pane` is unknown.
    pub fn preview_file(&mut self, pane: PaneId, path: PathBuf, mode: FileMode) -> Option<Opened> {
        let w = self.index_of_pane(pane)?;
        let ws = &self.workspaces[w];
        let tabs = &ws.pane(pane)?.tabs;
        let showing = tabs
            .iter()
            .find(|t| matches!(&t.kind, TabKind::File { path: p, .. } if *p == path))
            .map(|t| t.id);
        let preview = tabs
            .iter()
            .map(|t| t.id)
            .find(|id| self.previews.contains(id));
        let workspace = ws.id;
        let tab = match (showing, preview) {
            (Some(tab), _) => {
                self.set_file_mode(tab, mode);
                tab
            }
            (None, Some(tab)) => {
                let t = self
                    .workspaces
                    .iter_mut()
                    .flat_map(|w| &mut w.panes)
                    .flat_map(|p| &mut p.tabs)
                    .find(|t| t.id == tab)?;
                t.kind = TabKind::File { path, mode };
                // Another file: shown as source (M11ac).
                self.md_previews.retain(|&t| t != tab);
                tab
            }
            (None, None) => {
                let opened = self.add_tab(pane, TabKind::File { path, mode })?;
                self.previews.push(opened.tab);
                return Some(opened);
            }
        };
        self.select_tab(tab);
        Some(Opened {
            workspace,
            pane,
            tab,
        })
    }

    /// Whether `tab` is its pane's preview tab (M11t: drawn in italics).
    pub fn is_preview(&self, tab: TabId) -> bool {
        self.previews.contains(&tab) && self.tab(tab).is_some()
    }

    /// Keep `tab`: no longer its pane's preview. False when it wasn't one.
    pub fn pin(&mut self, tab: TabId) -> bool {
        let before = self.previews.len();
        self.previews.retain(|&t| t != tab);
        self.previews.len() != before
    }

    /// Whether file tab `tab` shows its Markdown rendered (M11ac: its Preview on).
    pub fn md_preview(&self, tab: TabId) -> bool {
        self.md_previews.contains(&tab)
    }

    /// M11ah: whether file tab `tab` shows its diff side by side.
    pub fn side_by_side(&self, tab: TabId) -> bool {
        self.side_by_sides.contains(&tab)
    }

    /// M11ah: turn file tab `tab`'s side by side on or off. False when `tab` is unknown, not a
    /// file tab, or already so.
    pub fn set_side_by_side(&mut self, tab: TabId, on: bool) -> bool {
        let is_file = self
            .tab(tab)
            .is_some_and(|t| matches!(t.kind, TabKind::File { .. }));
        if !is_file || self.side_by_side(tab) == on {
            return false;
        }
        if on {
            self.side_by_sides.push(tab);
        } else {
            self.side_by_sides.retain(|&t| t != tab);
        }
        true
    }

    /// The background-service session agent tab `tab`'s classic view opened in, if it has one.
    pub fn agent_classic(&self, tab: TabId) -> Option<u64> {
        self.agent_classics
            .iter()
            .find(|(t, _)| *t == tab)
            .map(|&(_, session)| session)
    }

    /// Note (or forget, `None`) the background-service session agent tab `tab`'s classic view
    /// opened in. False when `tab` is unknown, not an agent tab, or already so.
    pub fn set_agent_classic(&mut self, tab: TabId, session: Option<u64>) -> bool {
        let is_agent = self
            .tab(tab)
            .is_some_and(|t| matches!(t.kind, TabKind::Agent { .. }));
        if !is_agent || self.agent_classic(tab) == session {
            return false;
        }
        self.agent_classics.retain(|(t, _)| *t != tab);
        if let Some(session) = session {
            self.agent_classics.push((tab, session));
        }
        true
    }

    /// The account agent tab `tab` runs on (M11aw); None until the tab picks one.
    pub fn agent_account(&self, tab: TabId) -> Option<AccountId> {
        let found = self.agent_accounts.iter().find(|(t, _)| *t == tab);
        found.map(|(_, id)| id.clone())
    }

    /// Note the account agent tab `tab` runs on. False when `tab` is unknown, not an agent tab, or already so.
    pub fn set_agent_account(&mut self, tab: TabId, account: Option<AccountId>) -> bool {
        let is_agent = self
            .tab(tab)
            .is_some_and(|t| matches!(t.kind, TabKind::Agent { .. }));
        if !is_agent || self.agent_account(tab) == account {
            return false;
        }
        self.agent_accounts.retain(|(t, _)| *t != tab);
        self.agent_accounts.extend(account.map(|id| (tab, id)));
        true
    }

    /// Forget every agent tab's classic view in background-service session `session` (its
    /// terminal closed). False when none was there.
    pub fn forget_agent_classics_in(&mut self, session: u64) -> bool {
        let before = self.agent_classics.len();
        self.agent_classics.retain(|&(_, s)| s != session);
        self.agent_classics.len() != before
    }

    /// Turn file tab `tab`'s Markdown Preview on or off (M11ac). False when `tab` is unknown,
    /// not a file tab, or already so.
    pub fn set_md_preview(&mut self, tab: TabId, on: bool) -> bool {
        let is_file = self
            .tab(tab)
            .is_some_and(|t| matches!(t.kind, TabKind::File { .. }));
        if !is_file || self.md_preview(tab) == on {
            return false;
        }
        if on {
            self.md_previews.push(tab);
        } else {
            self.md_previews.retain(|&t| t != tab);
        }
        true
    }

    /// Show file tab `tab` in `mode`. False when `tab` is unknown, not a file tab, or already
    /// in `mode`.
    pub fn set_file_mode(&mut self, tab: TabId, mode: FileMode) -> bool {
        let found = self
            .workspaces
            .iter_mut()
            .flat_map(|w| &mut w.panes)
            .flat_map(|p| &mut p.tabs)
            .find(|t| t.id == tab);
        match found.map(|t| &mut t.kind) {
            Some(TabKind::File { mode: m, .. }) if *m != mode => {
                *m = mode;
                true
            }
            _ => false,
        }
    }

    /// Show something else in `tab` (a reconnected terminal, a browser's new page); returns
    /// what it showed. None when `tab` is unknown or another tab already shows the terminal.
    /// The caller ends the terminal it showed (the model only places terminals).
    pub fn set_kind(&mut self, tab: TabId, kind: TabKind) -> Option<TabKind> {
        if self.tab(tab).is_none() || self.shown_elsewhere(&kind, Some(tab)) {
            return None;
        }
        let t = self
            .workspaces
            .iter_mut()
            .flat_map(|w| &mut w.panes)
            .flat_map(|p| &mut p.tabs)
            .find(|t| t.id == tab)?;
        Some(std::mem::replace(&mut t.kind, kind))
    }

    /// Close `tab`. Its pane shows its right-hand neighbour (else its left) if it was showing
    /// it; a pane left with no tab closes (the pane that takes its space gets the focus), and a
    /// workspace left with no pane closes (the next in display order gets the focus, else the
    /// one before).
    pub fn close_tab(&mut self, tab: TabId) -> Option<Closed> {
        let (taken, mut closed) = self.take_tab(tab)?;
        self.md_previews.retain(|&t| t != tab);
        self.side_by_sides.retain(|&t| t != tab);
        self.agent_classics.retain(|(t, _)| *t != tab);
        self.agent_accounts.retain(|(t, _)| *t != tab);
        closed.tabs.insert(0, taken);
        Some(closed)
    }

    /// Make the terminal tabs match the terminals that run (`live`), a repair (by the rules
    /// they always match): a tab whose terminal is gone closes (as `close_tab`), and a live
    /// terminal no tab shows gets a workspace of its own at the end. What it repaired, for a
    /// log line; empty when they matched.
    pub fn reconcile(&mut self, live: &[u64]) -> Vec<String> {
        let mut repaired = Vec::new();
        let gone: Vec<(TabId, u64)> = self
            .panes()
            .flat_map(|p| &p.tabs)
            .filter_map(|t| match t.kind {
                TabKind::Terminal(id) if !live.contains(&id) => Some((t.id, id)),
                _ => None,
            })
            .collect();
        for (tab, id) in gone {
            self.close_tab(tab);
            repaired.push(format!("closed the tab of s{id}, which no longer runs"));
        }
        for &id in live {
            if self.terminal_tab(id).is_none() {
                let at = self.workspaces.len();
                self.new_workspace(at, TabKind::Terminal(id));
                repaired.push(format!("gave s{id}, shown by no tab, a workspace"));
            }
        }
        repaired
    }

    /// Move `tab` to `index` (clamped) in `pane`'s bar, in the same or another pane; it is shown
    /// and gets the focus. The pane it left closes if it is left empty, as for `close_tab` (the
    /// moved tab is not in `Closed::tabs`). None when either is unknown.
    pub fn move_tab(&mut self, tab: TabId, pane: PaneId, index: usize) -> Option<Closed> {
        let (_, from) = self.locate(tab)?;
        self.index_of_pane(pane)?;
        let closed = if from == pane {
            let p = self.pane_mut(pane)?;
            let at = p.tabs.iter().position(|t| t.id == tab)?;
            let moved = p.tabs.remove(at);
            p.tabs.insert(index.min(p.tabs.len()), moved);
            Closed::default()
        } else {
            // The target isn't the pane the tab leaves, so it outlives any close this causes.
            let (moved, closed) = self.take_tab(tab)?;
            let p = self.pane_mut(pane)?;
            p.tabs.insert(index.min(p.tabs.len()), moved);
            closed
        };
        self.select_tab(tab);
        Some(closed)
    }

    /// Where `tab` dropped at `drop` goes, as `move_tab` takes it: a pane, and an index in its
    /// bar once `tab` is out of it. A bar's gap; a workspace's row: the end of its focused (or
    /// last focused) pane. None when it would land where it is, or either is unknown.
    pub fn drop_place(&self, tab: TabId, drop: TabDrop) -> Option<(PaneId, usize)> {
        let (_, from) = self.locate(tab)?;
        let (pane, gap) = match drop {
            TabDrop::Bar { pane, gap } => (pane, gap),
            TabDrop::Workspace(ws) => {
                let ws = self.workspace(ws)?;
                (ws.focused, ws.pane(ws.focused)?.tabs.len())
            }
        };
        let tabs = &self.pane(pane)?.tabs;
        let gap = gap.min(tabs.len());
        if pane != from {
            return Some((pane, gap));
        }
        // Taking it out shifts the gaps after it one to the left.
        let at = tabs.iter().position(|t| t.id == tab)?;
        let index = if gap > at { gap - 1 } else { gap };
        (index != at).then_some((pane, index))
    }

    /// Show `tab` in its pane and give that pane, and its workspace, the focus.
    pub fn select_tab(&mut self, tab: TabId) -> bool {
        let Some((_, pane)) = self.locate(tab) else {
            return false;
        };
        if let Some(p) = self.pane_mut(pane) {
            p.active = tab;
        }
        self.focus_pane(pane)
    }

    /// Give `pane`, and its workspace, the focus.
    pub fn focus_pane(&mut self, pane: PaneId) -> bool {
        let Some(w) = self.index_of_pane(pane) else {
            return false;
        };
        self.workspaces[w].focused = pane;
        self.focused = Some(self.workspaces[w].id);
        true
    }

    pub fn focus_workspace(&mut self, workspace: WorkspaceId) -> bool {
        let found = self.workspace(workspace).is_some();
        if found {
            self.focused = Some(workspace);
        }
        found
    }

    /// ⌃Tab / ⌃⇧Tab: show the next (or previous) tab of the focused pane, wrapping. None when
    /// it has only one.
    pub fn cycle_tab(&mut self, forward: bool) -> Option<TabId> {
        let p = self.pane_mut(self.focused_pane()?)?;
        let n = p.tabs.len();
        if n < 2 {
            return None;
        }
        let at = p.tabs.iter().position(|t| t.id == p.active)?;
        let next = if forward {
            (at + 1) % n
        } else {
            (at + n - 1) % n
        };
        p.active = p.tabs[next].id;
        Some(p.active)
    }

    /// Move a workspace to `to` in sidebar order. False (no change) when out of range.
    pub fn move_workspace(&mut self, workspace: WorkspaceId, to: usize) -> bool {
        let Some(from) = self.workspaces.iter().position(|w| w.id == workspace) else {
            return false;
        };
        if to >= self.workspaces.len() {
            return false;
        }
        let ws = self.workspaces.remove(from);
        self.workspaces.insert(to, ws);
        true
    }

    pub fn set_name(&mut self, workspace: WorkspaceId, name: Option<String>) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.name = name)
            .is_some()
    }

    pub fn set_color(&mut self, workspace: WorkspaceId, color: Option<TabColor>) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.color = color)
            .is_some()
    }

    /// Where a sidebar drag put a workspace (`Placed`); none: its own group. False when there
    /// is no such workspace.
    /// Remember the folder (or host) workspace `workspace` belongs to.
    pub fn set_home(&mut self, workspace: WorkspaceId, home: Option<Placed>) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.home = home)
            .is_some()
    }

    pub fn set_placed(&mut self, workspace: WorkspaceId, placed: Option<Placed>) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.placed = placed)
            .is_some()
    }

    pub fn set_pinned(&mut self, workspace: WorkspaceId, pinned: bool) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.pinned = pinned)
            .is_some()
    }

    /// Unpin a workspace and put it back with its group (by `group`; the ungrouped ones are one
    /// too): right after the last unpinned workspace of that group, so the groups' order stays;
    /// with none, where it is.
    /// False when there is no such workspace.
    pub fn unpin<K: PartialEq>(
        &mut self,
        workspace: WorkspaceId,
        group: impl Fn(&Workspace) -> Option<K>,
    ) -> bool {
        let Some(w) = self.workspace(workspace) else {
            return false;
        };
        let key = group(w);
        let last = self
            .workspaces
            .iter()
            .rposition(|w| w.id != workspace && !w.pinned && group(w) == key);
        self.set_pinned(workspace, false);
        let Some(last) = last else {
            return true;
        };
        let from = self.workspaces.iter().position(|w| w.id == workspace);
        // Right after it: one place less when it came from before it.
        let to = if from.is_some_and(|f| f < last) {
            last
        } else {
            last + 1
        };
        self.move_workspace(workspace, to);
        true
    }

    /// A divider drag: see `Node::set_ratio`.
    pub fn set_ratio(&mut self, workspace: WorkspaceId, path: &[bool], ratio: f32) -> bool {
        self.workspace_mut(workspace)
            .is_some_and(|w| w.layout.set_ratio(path, ratio))
    }

    pub fn equalize(&mut self, workspace: WorkspaceId) -> bool {
        self.workspace_mut(workspace)
            .map(|w| w.layout.equalize())
            .is_some()
    }

    /// The workspace's ring: its most urgent terminal (Waiting > Done > Working > Idle; a tie
    /// goes to the first in reading order) and that status. None when it has no terminal.
    pub fn rollup(
        &self,
        workspace: WorkspaceId,
        status: impl Fn(u64) -> Status,
    ) -> Option<(u64, Status)> {
        let mut best: Option<(u64, Status)> = None;
        for id in self.terminals(workspace) {
            let s = status(id);
            if best.is_none_or(|(_, b)| groups::urgency(s) > groups::urgency(b)) {
                best = Some((id, s));
            }
        }
        best
    }

    /// Every rule the ops keep; the first one broken, if any.
    pub fn check(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        let mut terminals = HashSet::new();
        let mut fresh = |id: u64, what: &str| {
            if id >= self.next_id {
                Err(format!("{what} {id} was never handed out"))
            } else if !ids.insert(id) {
                Err(format!("{what} {id}: the id is used twice"))
            } else {
                Ok(())
            }
        };
        for ws in &self.workspaces {
            fresh(ws.id.0, "workspace")?;
            let leaves = ws.layout.leaves();
            let mut placed: Vec<PaneId> = ws.panes.iter().map(|p| p.id).collect();
            let mut in_layout = leaves.clone();
            placed.sort();
            in_layout.sort();
            if placed != in_layout {
                return Err(format!(
                    "workspace {:?}: layout {leaves:?} vs panes {placed:?}",
                    ws.id
                ));
            }
            if !ratios_in_range(&ws.layout) {
                return Err(format!("workspace {:?}: a ratio out of range", ws.id));
            }
            if !leaves.contains(&ws.focused) {
                return Err(format!("workspace {:?}: focuses a pane it hasn't", ws.id));
            }
            for p in &ws.panes {
                fresh(p.id.0, "pane")?;
                if !p.tabs.iter().any(|t| t.id == p.active) {
                    return Err(format!("pane {:?}: shows a tab it hasn't", p.id));
                }
                for t in &p.tabs {
                    fresh(t.id.0, "tab")?;
                    if let TabKind::Terminal(id) = t.kind
                        && !terminals.insert(id)
                    {
                        return Err(format!("terminal s{id} is in two tabs"));
                    }
                }
            }
        }
        match self.focused {
            None if self.workspaces.is_empty() => Ok(()),
            None => Err("no workspace is focused".into()),
            Some(id) if self.workspace(id).is_some() => Ok(()),
            Some(id) => Err(format!("the focused workspace {id:?} is gone")),
        }
    }

    /// The model for the file, workspaces in sidebar order, and the focused one's index.
    /// `session` gives a terminal's index in the file's `sessions`; a terminal without one is
    /// left out (and a pane or workspace left empty by that with it).
    pub fn to_saved(
        &self,
        session: impl Fn(u64) -> Option<usize>,
    ) -> (Vec<SavedWorkspace>, Option<usize>) {
        let mut saved = Vec::new();
        let mut active = None;
        for ws in &self.workspaces {
            let mut kept = Vec::new();
            let layout = filter_leaves(&ws.layout, &mut |&id: &PaneId| {
                let pane = ws.pane(id)?;
                let mut tabs = Vec::new();
                let mut shown = 0;
                for t in &pane.tabs {
                    let tab = match &t.kind {
                        TabKind::Terminal(id) => {
                            let Some(session) = session(*id) else {
                                continue;
                            };
                            SavedTab::Terminal { session }
                        }
                        TabKind::Browser { url } => SavedTab::Browser { url: url.clone() },
                        TabKind::File { path, mode } => SavedTab::File {
                            path: path.clone(),
                            mode: *mode,
                            preview: self.md_preview(t.id),
                            side_by_side: self.side_by_side(t.id),
                        },
                        TabKind::Agent {
                            provider,
                            cwd,
                            conversation,
                            mode,
                            title,
                            model,
                            effort,
                        } => SavedTab::Agent {
                            provider: provider.clone(),
                            cwd: cwd.clone(),
                            conversation: conversation.clone(),
                            mode: mode.clone(),
                            title: title.clone(),
                            model: model.clone(),
                            effort: effort.clone(),
                            classic: self.agent_classic(t.id),
                            // System is not written: a tab without one reads as System.
                            account: self.agent_account(t.id).filter(|a| !a.is_system()),
                        },
                    };
                    if t.id == pane.active {
                        shown = tabs.len();
                    }
                    tabs.push(tab);
                }
                (!tabs.is_empty()).then(|| {
                    kept.push(id);
                    SavedPane {
                        tabs,
                        active: shown,
                    }
                })
            });
            let Some(layout) = layout else { continue };
            if self.focused == Some(ws.id) {
                active = Some(saved.len());
            }
            saved.push(SavedWorkspace {
                name: ws.name.clone(),
                color: ws.color,
                pinned: ws.pinned,
                placed: ws.placed.clone(),
                home: ws.home.clone(),
                layout,
                focused: kept.iter().position(|&p| p == ws.focused).unwrap_or(0),
            });
        }
        (saved, active)
    }

    /// The model from a saved file. `terminals[i]` is the terminal opened for saved session `i`
    /// (none: it didn't start). A tab whose session is unknown, didn't start or is already shown
    /// is dropped, then empty panes and workspaces; a started session no tab shows becomes a
    /// workspace of its own at the end, so no terminal is lost. `active` is the focused
    /// workspace's index in `saved`.
    pub fn from_saved(
        saved: &[SavedWorkspace],
        active: Option<usize>,
        terminals: &[Option<u64>],
    ) -> Self {
        let mut m = Model::new();
        let mut used = vec![false; terminals.len()];
        let mut shown = HashSet::new();
        let mut focused = None;
        for (i, sw) in saved.iter().enumerate() {
            let mut panes = Vec::new();
            let mut by_place = Vec::new(); // the saved panes in reading order: kept or not
            let layout = filter_leaves(&sw.layout, &mut |sp: &SavedPane| {
                let pane = m.restored_pane(sp, terminals, &mut used, &mut shown);
                by_place.push(pane.as_ref().map(|p| p.id));
                let id = pane.as_ref().map(|p| p.id);
                panes.extend(pane);
                id
            });
            let Some(layout) = layout else { continue };
            let id = WorkspaceId(m.next());
            let first = layout.leaves()[0];
            m.workspaces.push(Workspace {
                id,
                name: sw.name.clone(),
                color: sw.color,
                pinned: sw.pinned,
                placed: sw.placed.clone(),
                home: sw.home.clone(),
                focused: by_place.get(sw.focused).copied().flatten().unwrap_or(first),
                layout,
                panes,
            });
            if active == Some(i) {
                focused = Some(id);
            }
        }
        for (session, terminal) in terminals.iter().enumerate() {
            let Some(terminal) = *terminal else { continue };
            if used[session] || !shown.insert(terminal) {
                continue;
            }
            used[session] = true;
            let at = m.workspaces.len();
            m.new_workspace(at, TabKind::Terminal(terminal));
        }
        m.focused = focused.or_else(|| m.display_order().first().copied());
        m
    }

    /// The model from a version-1 file: each saved layout becomes a workspace and each of its
    /// panes a pane with one terminal tab; a session in no layout is a workspace of its own.
    /// Bad layouts (an unknown or repeated session) are dropped, so their sessions stand alone,
    /// as version 1 did. A workspace takes the first name and colour its sessions had (those
    /// were the sidebar row's). `terminals` is as for `from_saved`.
    pub fn from_old(state: &SavedState, terminals: &[Option<u64>]) -> Self {
        let (mut trees, _) = split_tree::sanitize(state.layouts.clone(), state.sessions.len());
        // Layouts were kept in the order they were made; the sidebar listed the sessions in
        // order, so each workspace goes where its first row was.
        trees.sort_by_key(|t| t.leaves().into_iter().min());
        let mut active = None;
        let saved: Vec<SavedWorkspace> = trees
            .iter()
            .enumerate()
            .map(|(i, tree)| {
                let order = tree.leaves();
                let sessions = order.iter().map(|&s| &state.sessions[s]);
                let at = state
                    .active
                    .and_then(|a| order.iter().position(|&s| s == a));
                if at.is_some() {
                    active = Some(i);
                }
                SavedWorkspace {
                    name: sessions.clone().find_map(|s| s.name.clone()),
                    color: sessions.clone().find_map(|s| s.color),
                    pinned: false,
                    placed: None,
                    home: None,
                    layout: tree.map(&|session| SavedPane {
                        tabs: vec![SavedTab::Terminal { session }],
                        active: 0,
                    }),
                    focused: at.unwrap_or(0),
                }
            })
            .collect();
        Self::from_saved(&saved, active, terminals)
    }

    /// The model from a saved file: by its workspaces (version 2), or else by the layouts of
    /// a version-1 file (`from_old`). `terminals` is as for `from_saved`.
    pub fn from_state(state: &SavedState, terminals: &[Option<u64>]) -> Self {
        if state.workspaces.is_empty() {
            Self::from_old(state, terminals)
        } else {
            Self::from_saved(&state.workspaces, state.active_workspace, terminals)
        }
    }

    /// A sidebar drag: move a workspace to `to` in display order, inside its own run (pinned or
    /// not). False (no change) when `to` is out of range or in the other run.
    pub fn move_workspace_display(&mut self, workspace: WorkspaceId, to: usize) -> bool {
        let Some(&target) = self.display_order().get(to) else {
            return false;
        };
        let pinned = |id| self.workspace(id).map(|w| w.pinned);
        if pinned(workspace) != pinned(target) {
            return false;
        }
        // Within one run, display order is sidebar order: taking the target's sidebar place
        // lands it before the target (moving up) or after it (moving down), as in display order.
        let Some(at) = self.workspaces.iter().position(|w| w.id == target) else {
            return false;
        };
        self.move_workspace(workspace, at)
    }

    /// Keep each group's workspaces in one run, as the sidebar draws them under one header:
    /// ungrouped ones first, then each group where it first appears; otherwise the order stays.
    /// Pinned workspaces keep their places (the sidebar shows them above the groups, in their own
    /// order), so the unpinned ones are grouped in the places left. True when something moved.
    pub fn group_together<K: PartialEq>(
        &mut self,
        group: impl Fn(&Workspace) -> Option<K>,
    ) -> bool {
        // The unpinned workspaces' places, and their groups.
        let places: Vec<usize> = (0..self.workspaces.len())
            .filter(|&i| !self.workspaces[i].pinned)
            .collect();
        let keys: Vec<Option<K>> = places.iter().map(|&i| group(&self.workspaces[i])).collect();
        // Each one's run: 0 for ungrouped, else 1 + where its group first appears.
        let run = |n: usize| match &keys[n] {
            None => 0,
            Some(k) => 1 + keys.iter().position(|q| q.as_ref() == Some(k)).unwrap_or(n),
        };
        let mut sorted: Vec<usize> = (0..keys.len()).collect();
        sorted.sort_by_key(|&n| run(n)); // stable: the order inside a run stays
        let mut order: Vec<usize> = (0..self.workspaces.len()).collect();
        for (&place, &n) in places.iter().zip(&sorted) {
            order[place] = places[n];
        }
        if order.iter().enumerate().all(|(at, &i)| at == i) {
            return false;
        }
        let mut old: Vec<Option<Workspace>> = std::mem::take(&mut self.workspaces)
            .into_iter()
            .map(Some)
            .collect();
        self.workspaces = order.into_iter().filter_map(|i| old[i].take()).collect();
        true
    }

    /// The group the sidebar shows workspace `ws` in: where a drag put it, else its own
    /// (`own_group`: its first terminal's, by `terminal_group`, else its home).
    pub fn shown_group_of(
        &self,
        ws: WorkspaceId,
        terminal_group: impl Fn(u64) -> Option<groups::GroupKey>,
    ) -> Option<groups::GroupKey> {
        let w = self.workspace(ws)?;
        let terminal = self.terminals(ws).first().and_then(|&t| terminal_group(t));
        shown_group(w.placed.as_ref(), own_group(terminal, w.home.as_ref()))
    }

    /// `group_together` by the groups the sidebar shows (`shown_group_of`), so an agent-only
    /// workspace stays in its home folder's run. True when something moved.
    pub fn regroup(&mut self, terminal_group: impl Fn(u64) -> Option<groups::GroupKey>) -> bool {
        let shown: Vec<(WorkspaceId, Option<groups::GroupKey>)> = self
            .workspaces
            .iter()
            .map(|w| (w.id, self.shown_group_of(w.id, &terminal_group)))
            .collect();
        self.group_together(|w| {
            shown
                .iter()
                .find(|(id, _)| *id == w.id)
                .and_then(|(_, key)| key.clone())
        })
    }

    /// The next unused id (ids are shared by workspaces, panes and tabs).
    fn next(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// A pane with one tab showing `kind`.
    fn new_pane(&mut self, kind: TabKind) -> Pane {
        let id = PaneId(self.next());
        let tab = TabId(self.next());
        Pane {
            id,
            tabs: vec![Tab { id: tab, kind }],
            active: tab,
        }
    }

    /// A saved pane's tabs that can come back (their session started, and neither it nor its
    /// terminal is shown yet), marking those used; none when no tab can.
    fn restored_pane(
        &mut self,
        saved: &SavedPane,
        terminals: &[Option<u64>],
        used: &mut [bool],
        shown: &mut HashSet<u64>,
    ) -> Option<Pane> {
        let mut tabs = Vec::new();
        let mut active = None;
        for (i, st) in saved.tabs.iter().enumerate() {
            let kind = match st {
                SavedTab::Terminal { session } => {
                    let Some(Some(terminal)) = terminals.get(*session) else {
                        continue;
                    };
                    if used[*session] || !shown.insert(*terminal) {
                        continue;
                    }
                    used[*session] = true;
                    TabKind::Terminal(*terminal)
                }
                SavedTab::Browser { url } => TabKind::Browser { url: url.clone() },
                // A file gone since comes back too: its tab says so (M11g Task 6).
                SavedTab::File { path, mode, .. } => TabKind::File {
                    path: path.clone(),
                    mode: *mode,
                },
                // An unknown provider comes back too: Task 7's view shows the error.
                SavedTab::Agent {
                    provider,
                    cwd,
                    conversation,
                    mode,
                    title,
                    model,
                    effort,
                    ..
                } => TabKind::Agent {
                    provider: provider.clone(),
                    cwd: cwd.clone(),
                    conversation: conversation.clone(),
                    mode: mode.clone(),
                    title: title.clone(),
                    model: model.clone(),
                    effort: effort.clone(),
                },
            };
            let id = TabId(self.next());
            if i == saved.active {
                active = Some(id);
            }
            if let SavedTab::File { preview: true, .. } = st {
                self.md_previews.push(id);
            }
            if let SavedTab::File {
                side_by_side: true, ..
            } = st
            {
                self.side_by_sides.push(id);
            }
            if let SavedTab::Agent {
                classic: Some(session),
                ..
            } = st
            {
                self.agent_classics.push((id, *session));
            }
            if let SavedTab::Agent { account, .. } = st {
                let account = account.clone().unwrap_or_else(AccountId::system);
                self.agent_accounts.push((id, account));
            }
            tabs.push(Tab { id, kind });
        }
        let first = tabs.first()?.id;
        Some(Pane {
            id: PaneId(self.next()),
            active: active.unwrap_or(first),
            tabs,
        })
    }

    fn panes(&self) -> impl Iterator<Item = &Pane> {
        self.workspaces.iter().flat_map(|w| &w.panes)
    }

    fn workspace_mut(&mut self, id: WorkspaceId) -> Option<&mut Workspace> {
        self.workspaces.iter_mut().find(|w| w.id == id)
    }

    fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.workspaces
            .iter_mut()
            .flat_map(|w| &mut w.panes)
            .find(|p| p.id == id)
    }

    fn index_of_pane(&self, pane: PaneId) -> Option<usize> {
        self.workspaces
            .iter()
            .position(|w| w.panes.iter().any(|p| p.id == pane))
    }

    /// Whether `kind` is a terminal some tab other than `except` already shows (a page or a file
    /// may be open in any number of tabs).
    fn shown_elsewhere(&self, kind: &TabKind, except: Option<TabId>) -> bool {
        matches!(kind, TabKind::Terminal(_))
            && self
                .panes()
                .flat_map(|p| &p.tabs)
                .any(|t| t.kind == *kind && Some(t.id) != except)
    }

    /// Take `tab` out of its pane, closing the pane (and then its workspace) if it is left
    /// empty; the focus moves per `close_tab`.
    fn take_tab(&mut self, tab: TabId) -> Option<(Tab, Closed)> {
        let (_, pane) = self.locate(tab)?;
        // Closed or moved to another pane: no longer a preview.
        self.pin(tab);
        let w = self.index_of_pane(pane)?;
        let mut closed = Closed::default();
        let ws = &mut self.workspaces[w];
        let p = ws.pane_mut(pane)?;
        let at = p.tabs.iter().position(|t| t.id == tab)?;
        let taken = p.tabs.remove(at);
        if let Some(next) = p.tabs.get(at).or_else(|| p.tabs.last()) {
            if p.active == tab {
                p.active = next.id;
            }
            return Some((taken, closed));
        }
        // The pane is empty: it closes.
        ws.panes.retain(|p| p.id != pane);
        closed.panes.push(pane);
        let heir = ws.layout.heir(pane);
        let layout = std::mem::replace(&mut ws.layout, Node::Leaf(pane));
        match layout.remove(pane) {
            Some(rest) => {
                ws.layout = rest;
                if ws.focused == pane {
                    ws.focused = heir.unwrap_or_else(|| ws.layout.leaves()[0]);
                }
            }
            None => {
                closed.workspaces.push(ws.id);
                self.remove_workspace(w);
            }
        }
        Some((taken, closed))
    }

    /// Remove the workspace at `w` in sidebar order; if it was focused, the next in display
    /// order gets the focus, else the one before.
    fn remove_workspace(&mut self, w: usize) -> Workspace {
        let id = self.workspaces[w].id;
        if self.focused == Some(id) {
            let order = self.display_order();
            let at = order.iter().position(|&o| o == id).unwrap_or(0);
            self.focused = order
                .get(at + 1)
                .or_else(|| at.checked_sub(1).and_then(|b| order.get(b)))
                .copied();
        }
        self.workspaces.remove(w)
    }
}

impl Workspace {
    pub fn pane(&self, id: PaneId) -> Option<&Pane> {
        self.panes.iter().find(|p| p.id == id)
    }

    fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|p| p.id == id)
    }
}

/// The session the file's focused tab shows (its index in `sessions`): by the focused
/// workspace's focused pane's shown tab (version 2), else the active session (version 1). None
/// when that is out of range.
pub fn saved_focus(state: &SavedState) -> Option<SavedFocus> {
    if state.workspaces.is_empty() {
        return state.active.map(SavedFocus::Terminal);
    }
    let ws = state.workspaces.get(state.active_workspace?)?;
    let pane = nth_leaf(&ws.layout, ws.focused)?;
    Some(match pane.tabs.get(pane.active)? {
        SavedTab::Terminal { session } => SavedFocus::Terminal(*session),
        SavedTab::Browser { .. } => SavedFocus::Browser,
        SavedTab::File { .. } => SavedFocus::File,
        SavedTab::Agent { .. } => SavedFocus::Agent,
    })
}

/// What a file's focused tab showed: a saved session (its index in `sessions`), a page, or a
/// file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedFocus {
    Terminal(usize),
    Browser,
    File,
    Agent,
}

/// `node`'s `n`th leaf in reading order.
fn nth_leaf<T>(node: &Node<T>, n: usize) -> Option<&T> {
    fn walk<'a, T>(node: &'a Node<T>, n: &mut usize) -> Option<&'a T> {
        match node {
            Node::Leaf(leaf) if *n == 0 => Some(leaf),
            Node::Leaf(_) => {
                *n -= 1;
                None
            }
            Node::Split { first, second, .. } => walk(first, n).or_else(|| walk(second, n)),
        }
    }
    walk(node, &mut { n })
}

/// Saved workspaces with each terminal tab's session renumbered by `map` (none: left out, with
/// a pane or workspace it leaves empty); `active` follows its workspace (none if it went).
pub fn renumber(
    saved: &[SavedWorkspace],
    active: Option<usize>,
    map: impl Fn(usize) -> Option<usize>,
) -> (Vec<SavedWorkspace>, Option<usize>) {
    let mut kept = Vec::new();
    let mut kept_active = None;
    for (i, sw) in saved.iter().enumerate() {
        // Each saved pane's new place in reading order, if kept.
        let mut places: Vec<Option<usize>> = Vec::new();
        let mut placed = 0;
        let layout = filter_leaves(&sw.layout, &mut |sp: &SavedPane| {
            let mut tabs = Vec::new();
            let mut active = 0;
            for (t, tab) in sp.tabs.iter().enumerate() {
                let tab = match tab {
                    SavedTab::Terminal { session } => match map(*session) {
                        Some(session) => SavedTab::Terminal { session },
                        None => continue,
                    },
                    page_or_file => page_or_file.clone(),
                };
                if t <= sp.active {
                    active = tabs.len();
                }
                tabs.push(tab);
            }
            let pane = (!tabs.is_empty()).then(|| SavedPane { tabs, active });
            places.push(pane.as_ref().map(|_| placed));
            placed += usize::from(pane.is_some());
            pane
        });
        let Some(layout) = layout else { continue };
        if active == Some(i) {
            kept_active = Some(kept.len());
        }
        kept.push(SavedWorkspace {
            layout,
            focused: places.get(sw.focused).copied().flatten().unwrap_or(0),
            ..sw.clone()
        });
    }
    (kept, kept_active)
}

/// `node` with each leaf mapped by `keep` (in reading order); a leaf it drops gives its space
/// to its sibling, and ratios are clamped. None when every leaf is dropped.
fn filter_leaves<A, B>(node: &Node<A>, keep: &mut impl FnMut(&A) -> Option<B>) -> Option<Node<B>> {
    match node {
        Node::Leaf(a) => keep(a).map(Node::Leaf),
        Node::Split {
            axis,
            ratio,
            first,
            second,
        } => match (filter_leaves(first, keep), filter_leaves(second, keep)) {
            (Some(first), Some(second)) => Some(Node::Split {
                axis: *axis,
                ratio: split_tree::clamp_ratio(*ratio),
                first: Box::new(first),
                second: Box::new(second),
            }),
            (one, other) => one.or(other),
        },
    }
}

fn ratios_in_range<T>(node: &Node<T>) -> bool {
    match node {
        Node::Leaf(_) => true,
        Node::Split {
            ratio,
            first,
            second,
            ..
        } => {
            (split_tree::MIN_RATIO..=split_tree::MAX_RATIO).contains(ratio)
                && ratios_in_range(first)
                && ratios_in_range(second)
        }
    }
}

#[cfg(test)]
#[path = "layout_model_tests.rs"]
mod tests;
