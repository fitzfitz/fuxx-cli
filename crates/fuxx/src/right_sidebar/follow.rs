//! What the right sidebar follows, and when its panels look again: the focused terminal's folder (looked up off the UI
//! thread, on a focus change and every 2 s while the sidebar can be seen) or an agent tab's, and that folder's root.
//! Must not: draw.

use crate::terminal_layout::TerminalLayout;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{App, Context};

use super::Panel;
use crate::workspace::Workspace;
use crate::workspace_git::is_this_mac;
use fuxx_git::run::find_git;
use fuxx_git::status::{self as git_status};
use fuxx_term::process_cwd::process_cwd;
use fuxx_ui::platform::reduce_motion::WindowVisible;

/// How often the followed terminal's folder is looked up again while the sidebar can be seen,
/// and the shown panel (Files or Changes) refreshed.
pub const REFRESH: Duration = Duration::from_secs(2);

/// What a focused tab gives the right sidebar to follow: a terminal (its folder looked up), an
/// agent tab's folder (your report: "agent tab doesnt update the right panel"), or nothing new
/// (a browser or file tab keeps what was followed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Follow {
    Terminal(u64),
    Folder(PathBuf),
    Keep,
}

/// The tree's root for a terminal in `folder` (off the UI thread): the repo's top folder, else
/// the folder; both by their real paths (git prints them so: `/private/var`, not `/var`). Also
/// whether it's a repo, and the folder from the root (to open and select). None when git gave
/// no answer (`root_from`). No git at all: not a repo.
pub(crate) fn find_root(folder: &Path) -> Option<(PathBuf, bool, Option<PathBuf>)> {
    let real = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    let top = match find_git() {
        Some(git) => git_status::repo_root_at(&git, &real),
        None => Some(None),
    };
    root_from(&real, top)
}

/// What a root lookup found for a folder whose real path is `real`, from git's answer
/// (`git_status::repo_root_at`): a repo's top folder (by its real path), or "not a repo" (the
/// folder is the root); with whether it's a repo and the folder from the root. None: no answer
/// (git failed, or took longer than the cap), so the folder stays un-rooted and is asked again
/// later (`needs_root`), not taken for "not a repo" until it moves.
pub(crate) fn root_from(
    real: &Path,
    top: Option<Option<PathBuf>>,
) -> Option<(PathBuf, bool, Option<PathBuf>)> {
    let top = top?;
    let in_repo = top.is_some();
    let root = top
        .map(|t| std::fs::canonicalize(&t).unwrap_or(t))
        .unwrap_or_else(|| real.to_path_buf());
    let revealed = real.strip_prefix(&root).ok().map(Path::to_path_buf);
    Some((root, in_repo, revealed))
}

/// Whether a refresh (or a root lookup asked again) that last started at `last` (none: never)
/// is due `now`, `wait` after it.
pub(crate) fn due(last: Option<Instant>, wait: Duration, now: Instant) -> bool {
    last.is_none_or(|at| now.saturating_duration_since(at) >= wait)
}

/// The wait before the next refresh, after one that waited `wait`: `REFRESH` after a good git
/// status; after a failed or slow one, twice as long, up to 30 s (2 → 4 → 8 → 16 → 30 s).
pub fn back_off(wait: Duration, ok: bool) -> Duration {
    const MOST: Duration = Duration::from_secs(30);
    if ok { REFRESH } else { (wait * 2).min(MOST) }
}

/// A terminal's folder: what it `reported` (OSC 7, already checked to be about this Mac for a
/// local one), else for a local one the kernel's answer (`cwd`, asked only then) and then the
/// folder it started in (`project`). An SSH terminal's is only what it reported: the rest are
/// this Mac's, not the far machine's.
pub fn resolve_folder(
    reported: Option<PathBuf>,
    ssh: bool,
    cwd: impl FnOnce() -> Option<PathBuf>,
    project: Option<PathBuf>,
) -> Option<PathBuf> {
    if ssh {
        return reported;
    }
    reported.or_else(cwd).or(project)
}

/// Whether terminal `id`'s folder is looked up `now`, the last lookup having been `last` (the
/// terminal and when): for a terminal not looked up last, at once; else every `REFRESH`.
pub fn lookup_due(last: Option<(u64, Instant)>, id: u64, now: Instant) -> bool {
    match last {
        Some((of, at)) if of == id => now.saturating_duration_since(at) >= REFRESH,
        _ => true,
    }
}

impl Workspace {
    /// The folder the right sidebar shows, and whether its terminal is an SSH one: the followed
    /// terminal's, as last looked up; before the first lookup for it, what is known without
    /// asking the kernel (its report, else the folder it started in). None with no terminal
    /// followed yet, or none found.
    pub(crate) fn right_sidebar_folder(&self, cx: &App) -> Option<(PathBuf, bool)> {
        // An agent tab followed: its folder (a local one, never SSH).
        if let Some(folder) = &self.right_sidebar.agent_folder {
            return Some((folder.clone(), false));
        }
        let id = self.right_sidebar.followed?;
        if let Some((of, folder, ssh)) = &self.right_sidebar.found
            && *of == id
        {
            return folder.clone().map(|f| (f, *ssh));
        }
        let session = self.sessions.items().iter().find(|s| s.id == id)?;
        let ssh = session.ssh.is_some();
        let (reported, _) = self.reported_folder(id, cx)?;
        resolve_folder(reported, ssh, || None, session.project.clone()).map(|f| (f, ssh))
    }

    /// Terminal `id`'s OSC 7 report (counted for a local terminal only when it is about this
    /// Mac) and its shell's pid; none for an unknown terminal.
    pub(crate) fn reported_folder(
        &self,
        id: u64,
        cx: &App,
    ) -> Option<(Option<PathBuf>, Option<u32>)> {
        let session = self.sessions.items().iter().find(|s| s.id == id)?;
        let ssh = session.ssh.is_some();
        let (reported, pid) = session.view.read(cx).working_folder();
        let hostname = self.places.hostname.as_deref();
        let reported = reported
            .filter(|r| ssh || is_this_mac(&r.host, hostname))
            .map(|r| r.path);
        Some((reported, pid))
    }

    /// Whether the followed terminal's folder can be looked up: the sidebar is open, the window
    /// can be seen, and nothing is frozen (the UI screenshots).
    pub(super) fn right_sidebar_wanted(&self, cx: &App) -> bool {
        let seen = cx.try_global::<WindowVisible>().is_none_or(|w| w.visible);
        !self.right_sidebar.hidden && seen && !self.places.frozen
    }

    /// Follow the focused terminal (a browser or file tab focused: keep the last one) and
    /// redraw when that's another one: the status bar describes it. The focus moving calls it
    /// (`note_active`: a row or tab chosen, a session opened or closed); for any other route,
    /// so does each frame once drawn (`Workspace::render`'s deferred check), never while drawing
    /// (a redraw asked for then reaches no one).
    pub(crate) fn follow_terminal(&mut self, cx: &mut Context<Self>) {
        // An agent tab focused: its folder; a terminal focused: back to terminals.
        let tab = self.model.focused_tab();
        let focused = tab.and_then(|t| Some(self.item_facts(t)?.follow));
        match focused {
            Some(Follow::Folder(folder)) => {
                if self.right_sidebar.followed_agent != tab {
                    self.right_sidebar.followed_agent = tab;
                    cx.notify();
                }
                if self.right_sidebar.agent_folder.as_ref() != Some(&folder) {
                    self.right_sidebar.agent_folder = Some(folder);
                    self.right_sidebar.refresh_now();
                    cx.notify();
                }
                // The Agents panel lists this tab's agent and folder (unchanged: nothing).
                self.sync_agent_sessions(cx);
                return;
            }
            Some(Follow::Terminal(_)) if self.right_sidebar.agent_folder.is_some() => {
                self.right_sidebar.agent_folder = None;
                self.right_sidebar.followed_agent = None;
                self.right_sidebar.refresh_now();
                cx.notify();
            }
            _ => {}
        }
        // None followed yet (relaunched with a file or browser tab focused): the focused
        // workspace's first terminal, else the active one.
        let id = self.focused_terminal().or_else(|| {
            self.right_sidebar
                .followed
                .is_none()
                .then(|| self.first_terminal_to_follow())
                .flatten()
        });
        if let Some(id) = id
            && self.right_sidebar.followed.replace(id) != Some(id)
        {
            // Another terminal: its files or changes at once.
            self.right_sidebar.refresh_now();
            cx.notify();
        }
    }

    /// Look the followed terminal's folder up where due (`lookup_due`: at once for a newly
    /// followed terminal, else every 2 s) and bring the shown panel up to date (only that one:
    /// Files or Changes; Activity asks nothing). `render` calls it on every frame (the terminal
    /// followed as last found), the 2 s refresh between frames (following first).
    pub(crate) fn refresh_right_sidebar(&mut self, cx: &mut Context<Self>) {
        if !self.right_sidebar_wanted(cx) {
            return;
        }
        self.look_up_right_sidebar_folder(cx);
        // Whether the folder is a repo, whichever panel shows: the strip hides the git tab
        // outside one.
        self.root_changes(cx);
        let repo = self.right_sidebar.changes.repo_known();
        match self.right_sidebar.panel.shown_as(repo, self.agents_shown()) {
            Panel::Files => self.refresh_files(cx),
            Panel::Changes => self.refresh_changes(cx),
            Panel::Activity | Panel::Agents => {}
        }
    }

    /// The terminal to follow when none has been: the focused workspace's first, else the
    /// active session's.
    fn first_terminal_to_follow(&self) -> Option<u64> {
        let workspace = self.model.focused_workspace();
        workspace
            .and_then(|w| self.model.terminals(w).first().copied())
            .or_else(|| self.sessions.active().map(|s| s.id))
    }

    /// Look the followed terminal's folder up, where due, off the UI thread.
    fn look_up_right_sidebar_folder(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.right_sidebar.followed else {
            return;
        };
        let now = Instant::now();
        if !lookup_due(self.right_sidebar.looked, id, now) {
            return;
        }
        let Some((reported, pid)) = self.reported_folder(id, cx) else {
            return;
        };
        let Some(session) = self.sessions.items().iter().find(|s| s.id == id) else {
            return;
        };
        let (ssh, project) = (session.ssh.is_some(), session.project.clone());
        self.right_sidebar.looked = Some((id, now));
        cx.spawn(async move |this, cx| {
            // The kernel lookup (`proc_pidinfo`) off the UI thread.
            let folder = cx
                .background_executor()
                .spawn(async move {
                    resolve_folder(reported, ssh, || pid.and_then(process_cwd), project)
                })
                .await;
            this.update(cx, |this, cx| {
                // An answer for a terminal no longer followed is dropped.
                let found = Some((id, folder, ssh));
                if this.right_sidebar.followed == Some(id) && this.right_sidebar.found != found {
                    this.right_sidebar.found = found;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Start the 2 s refresh unless it's running or not wanted (`right_sidebar_wanted`); it
    /// stops once it isn't, so a closed sidebar or a hidden window is never woken. `render`
    /// calls it, so opening the sidebar or showing the window again starts it.
    pub(crate) fn tick_right_sidebar(&mut self, cx: &mut Context<Self>) {
        if self.right_sidebar.ticking || !self.right_sidebar_wanted(cx) {
            return;
        }
        self.right_sidebar.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                let wanted = this
                    .update(cx, |this, cx| {
                        let wanted = this.right_sidebar_wanted(cx);
                        this.right_sidebar.ticking = wanted;
                        if wanted {
                            this.follow_terminal(cx);
                            this.refresh_right_sidebar(cx);
                        }
                        wanted
                    })
                    .unwrap_or(false);
                if !wanted {
                    break;
                }
            }
        })
        .detach();
    }

    /// Whether the followed terminal is an SSH one.
    pub(crate) fn followed_ssh(&self) -> bool {
        // An agent tab's folder is local.
        if self.right_sidebar.agent_folder.is_some() {
            return false;
        }
        let id = self.right_sidebar.followed;
        self.sessions
            .items()
            .iter()
            .any(|s| Some(s.id) == id && s.ssh.is_some())
    }
}
