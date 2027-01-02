//! Where each workspace is on the sidebar (M11b; Arch 2a moved it out of `git_branch`): its first
//! terminal's folder and that folder's branch, looked up off the UI thread and cached (`Places`), only
//! for rows on screen (`due`, `subjects`); the Workspace's `refresh_places` / `tick_places` drive it. A
//! folder report counts only when it is about this Mac (`is_this_mac`). git itself runs through
//! `git_branch`'s runner.

use fuxx_terminal_ui::layout::TerminalLayout;
use std::collections::HashMap;
use std::ffi::c_int;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{App, Context};

use crate::sidebar::SidebarRow;
use crate::workspace::{Session, Workspace};
use fuxx_git::run::{branch_at, find_git};
use fuxx_git::worktrees::Home;
use fuxx_term::process_cwd::process_cwd;
use fuxx_term::ssh_target::SshTarget;
use fuxx_ui::platform::reduce_motion::WindowVisible;
use fuxx_workspace::model::groups::GroupKey;

/// How often a row's folder and branch are looked up again, at most.
pub const REFRESH: Duration = Duration::from_secs(5);

/// How often the rows on screen are checked for a lookup that's due (`tick_folders`), and how
/// often a frame may restart the places' and programs' refreshes (`Places::check_due`).
pub const CHECK: Duration = Duration::from_secs(1);

/// Whether a folder report naming `host` is about this Mac (named `hostname`): no host,
/// `localhost`, or this Mac's name, whatever the case and with or without `.local`.
pub fn is_this_mac(host: &str, hostname: Option<&str>) -> bool {
    let name = |h: &str| {
        let h = h.trim_end_matches('.').to_ascii_lowercase();
        h.strip_suffix(".local").map(str::to_string).unwrap_or(h)
    };
    let host = name(host);
    host.is_empty() || host == "localhost" || hostname.is_some_and(|me| name(me) == host)
}

unsafe extern "C" {
    fn gethostname(name: *mut std::ffi::c_char, len: usize) -> c_int;
}

/// This Mac's name, as the shells see it.
pub fn this_hostname() -> Option<String> {
    let mut buf = [0u8; 256];
    // SAFETY: the buffer is as long as said; the name comes back NUL-terminated (or cut).
    if unsafe { gethostname(buf.as_mut_ptr().cast(), buf.len()) } != 0 {
        return None;
    }
    let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let name = String::from_utf8_lossy(&buf[..len]).into_owned();
    (!name.is_empty()).then_some(name)
}

/// Whether something last looked up at `last` (none: never) is looked up again `now`: only for
/// a row on screen (`visible`), and only once `REFRESH` has passed.
pub fn due(last: Option<Instant>, now: Instant, visible: bool) -> bool {
    visible && last.is_none_or(|at| now.saturating_duration_since(at) >= REFRESH)
}

/// Where the workspaces are as the sidebar shows them, and the lookups behind it. Kept by the
/// Workspace on the UI thread; git runs elsewhere and reports back (`set_branch`).
#[derive(Default)]
pub struct Places {
    /// Each terminal's working folder (by `sN`; none: not found) as last looked up, and when.
    folders: HashMap<u64, (Option<PathBuf>, Instant)>,
    /// Each folder's branch (none: not in a repo) and when it was last asked for.
    branches: HashMap<PathBuf, (Option<String>, Instant)>,
    /// The linked worktree each folder is in, looked up once (none: in none, or not known yet).
    homes: HashMap<PathBuf, Option<Home>>,
    /// How each SSH host was last reached by a new workspace (its tmux option), this run.
    hosts: HashMap<String, SshTarget>,
    /// git, once looked for (inner none: not on this Mac).
    git: Option<Option<PathBuf>>,
    /// Nothing is looked up (the UI screenshots set what they show).
    pub frozen: bool,
    /// Your home folder, which rows show as `~`.
    pub home: Option<PathBuf>,
    /// This Mac's name (`gethostname`): a local terminal's folder report counts only when it's
    /// about this Mac (`is_this_mac`).
    pub hostname: Option<String>,
    /// When a frame next restarts the places' and programs' refreshes (`check_due`).
    next_check: Option<Instant>,
    /// Whether the 5 s refresh is running (only while a row can be seen).
    ticking: bool,
    /// Whether the 1 s folder check is running (`tick_folders`; only while a row can be seen).
    checking: bool,
}

impl Places {
    /// With `home` shown as `~`.
    pub fn new(home: Option<PathBuf>, hostname: Option<String>) -> Self {
        Self {
            home,
            hostname,
            ..Self::default()
        }
    }

    /// Whether a frame restarts the places' and programs' refreshes `now` (at most once every
    /// `CHECK`): each restart builds the rows, so a frame between them doesn't.
    pub fn check_due(&mut self, now: Instant) -> bool {
        if self.next_check.is_some_and(|next| now < next) {
            return false;
        }
        self.next_check = Some(now + CHECK);
        true
    }

    /// `target` is how its host is reached from now on.
    pub fn reached(&mut self, target: SshTarget) {
        self.hosts.insert(target.host.clone(), target);
    }

    /// How `host` was last reached.
    pub fn host(&self, host: &str) -> Option<&SshTarget> {
        self.hosts.get(host)
    }

    /// Terminal `id`'s working folder as last found.
    pub fn folder(&self, id: u64) -> Option<&Path> {
        self.folders.get(&id)?.0.as_deref()
    }

    /// The branch checked out in `folder`, as last found.
    pub fn branch(&self, folder: &Path) -> Option<&str> {
        self.branches.get(folder)?.0.as_deref()
    }

    /// Terminal `id`'s folder and its branch, as last found (the composer's context row).
    pub fn place(&self, id: u64) -> (Option<PathBuf>, Option<String>) {
        let folder = self.folder(id);
        let branch = folder.and_then(|f| self.branch(f)).map(str::to_string);
        (folder.map(Path::to_path_buf), branch)
    }

    /// The linked worktree `folder` is in, as far as looked up.
    pub fn home_in(&self, folder: &Path) -> Option<&Home> {
        self.homes.get(folder)?.as_ref()
    }

    /// The group `key`'s tabs are shown in: a worktree's folder is its project's.
    pub fn project_key(&self, key: GroupKey) -> GroupKey {
        match key {
            GroupKey::Folder(folder) => {
                let main = self.home_in(&folder).map(|home| home.main.clone());
                GroupKey::Folder(main.unwrap_or(folder))
            }
            host => host,
        }
    }

    /// Those of `folders` whose worktree was never looked up, each once; noted as asked.
    pub fn unknown_homes(&mut self, folders: Vec<PathBuf>) -> Vec<PathBuf> {
        let mut unknown = folders;
        unknown.retain(|folder| {
            let new = !self.frozen && !self.homes.contains_key(folder);
            if new {
                self.homes.insert(folder.clone(), None);
            }
            new
        });
        unknown
    }

    pub fn learn_homes(&mut self, found: Vec<(PathBuf, Home)>) {
        for (folder, home) in found {
            self.homes.insert(folder, Some(home));
        }
    }

    /// Whether terminal `id`'s folder is looked up `now` (its row is on screen).
    pub fn folder_due(&self, id: u64, now: Instant) -> bool {
        !self.frozen && due(self.folders.get(&id).map(|(_, at)| *at), now, true)
    }

    /// Terminal `id` reported a new folder: look it up at the next refresh, not 5 s on
    /// (2026-11-11). Its branch is asked for then too, once per folder (`ask_branch`).
    pub fn folder_moved(&mut self, id: u64) {
        self.folders.remove(&id);
    }

    pub fn set_folder(&mut self, id: u64, folder: Option<PathBuf>, now: Instant) {
        self.folders.insert(id, (folder, now));
    }

    /// If `folder`'s branch is due `now`, note it as asked (the last answer stays until the new
    /// one comes) and give the git to ask with; none when it isn't due or there is no git.
    pub fn ask_branch(&mut self, folder: &Path, now: Instant) -> Option<PathBuf> {
        let last = self.branches.get(folder).map(|(_, at)| *at);
        if self.frozen || !due(last, now, true) {
            return None;
        }
        let git = self.git()?;
        let branch = self.branches.remove(folder).and_then(|(b, _)| b);
        self.branches.insert(folder.to_path_buf(), (branch, now));
        Some(git)
    }

    /// This Mac's git (looked for once), or none.
    pub fn git(&mut self) -> Option<PathBuf> {
        self.git.get_or_insert_with(find_git).clone()
    }

    /// git's answer for `folder`; true when the branch changed.
    pub fn set_branch(&mut self, folder: &Path, branch: Option<String>) -> bool {
        match self.branches.get_mut(folder) {
            Some((old, _)) if *old != branch => {
                *old = branch;
                true
            }
            Some(_) => false,
            None => {
                self.branches
                    .insert(folder.to_path_buf(), (branch, Instant::now()));
                true
            }
        }
    }

    /// Forget terminals that are gone (by their ids still open), and what was looked up for folders
    /// no terminal is in any more, but for those `used` otherwise (`Workspace::tab_folders`).
    pub fn retain(&mut self, open: impl Fn(u64) -> bool, used: &[PathBuf]) {
        self.folders.retain(|id, _| open(*id));
        let held: Vec<&PathBuf> = self
            .folders
            .values()
            .filter_map(|(f, _)| f.as_ref())
            .chain(used)
            .collect();
        self.branches.retain(|folder, _| held.contains(&folder));
        self.homes.retain(|folder, _| held.contains(&folder));
    }
}

/// The terminals (by id) whose facts are on screen, each once, in order: one per row in view
/// (`rows`; none for a row without one), then `followed` (the status bar's).
pub fn subjects(rows: impl IntoIterator<Item = Option<u64>>, followed: Option<u64>) -> Vec<u64> {
    let mut ids: Vec<u64> = Vec::new();
    for id in rows.into_iter().chain([followed]).flatten() {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

impl Workspace {
    /// The sessions (by place in the list) whose places are on screen, each once (`subjects`):
    /// each row in view's first terminal (its second line's place; none with the sidebar
    /// hidden), then the terminal the status bar follows.
    fn place_subjects(&self) -> Vec<usize> {
        let rows = self.rows_in_view(Instant::now());
        let firsts = rows.iter().map(|row| match row {
            SidebarRow::Workspace(w) => self.model.terminals(w.workspace).first().copied(),
            SidebarRow::Header(_) => None,
        });
        subjects(firsts, self.right_sidebar.followed)
            .into_iter()
            .filter_map(|id| self.index_of(id))
            .collect()
    }

    /// Whether rows' places can be looked up: the window can be seen (not hidden, minimised or
    /// covered: the signal the marks' ticker reads) and they aren't frozen.
    fn places_seen(&self, cx: &App) -> bool {
        let seen = cx.try_global::<WindowVisible>().is_none_or(|w| w.visible);
        seen && !self.places.frozen
    }

    /// Whether the places' refresh should run: they can be seen and a place is on screen.
    fn places_wanted(&self, cx: &App) -> bool {
        self.places_seen(cx)
            && (!self.place_subjects().is_empty()
                || self.right_sidebar.followed_agent.is_some()
                || !self.worktree_rows().is_empty())
    }

    /// Look up again, where due (`due`), the place of each terminal whose place is on screen
    /// (`place_subjects`): its folder at once (what it reported, else the kernel's
    /// answer for a local one, else the folder it started in; an SSH one's only as reported),
    /// and the branch there from git, off the UI thread. True when a folder changed (git's
    /// answer redraws when it comes).
    pub(crate) fn refresh_places(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.places_seen(cx) {
            return false;
        }
        let now = Instant::now();
        let mut changed = false;
        for i in self.place_subjects() {
            let session = &self.sessions.items()[i];
            let (id, ssh) = (session.id, session.ssh.is_some());
            if self.places.folder_due(id, now) {
                let (reported, pid) = (
                    session.view.read(cx).working_folder().0,
                    self.shell_pid(session, cx),
                );
                // A local terminal's report counts only when it's about this Mac (not a shell
                // reached over ssh from it): else the kernel's answer.
                let hostname = self.places.hostname.as_deref();
                let reported = reported
                    .filter(|r| ssh || is_this_mac(&r.host, hostname))
                    .map(|r| r.path);
                let folder = if ssh {
                    reported
                } else {
                    reported
                        .or_else(|| pid.and_then(process_cwd))
                        .or_else(|| session.project.clone())
                };
                changed |= self.places.folder(id) != folder.as_deref();
                self.places.set_folder(id, folder, now);
            }
            // No git over SSH: the folder is on another machine.
            let Some(folder) = self
                .places
                .folder(id)
                .filter(|_| !ssh)
                .map(Path::to_path_buf)
            else {
                continue;
            };
            self.ask_branch_at(folder, now, cx);
        }
        // The status bar's agent tab: the branch in its folder.
        if self.right_sidebar.followed_agent.is_some()
            && let Some(folder) = self.right_sidebar.agent_folder.clone()
        {
            self.ask_branch_at(folder, now, cx);
        }
        // The rows in worktrees, those with only an agent tab too: they say their branch.
        for folder in self.worktree_rows() {
            self.ask_branch_at(folder, now, cx);
        }
        self.look_up_homes(cx);
        changed
    }

    /// Ask git for the branch in `folder` where due (`ask_branch`), off the UI thread; redraw
    /// when it changes.
    fn ask_branch_at(&mut self, folder: PathBuf, now: Instant, cx: &mut Context<Self>) {
        let Some(git) = self.places.ask_branch(&folder, now) else {
            return;
        };
        let dir = folder.clone();
        cx.spawn(async move |this, cx| {
            let branch = cx
                .background_executor()
                .spawn(async move { branch_at(&git, &dir) })
                .await;
            this.update(cx, |this, cx| {
                if this.places.set_branch(&folder, branch) {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The 1 s folder check (`CHECK`): look up again the places due (`refresh_places`) and
    /// redraw when a folder changed. Its own timer runs it (`tick_folders`), never a frame: a
    /// redraw asked for while drawing reaches no one, and a `cd` with no OSC 7 must show with
    /// nothing else redrawing. True when a folder changed.
    pub(crate) fn check_folders(&mut self, cx: &mut Context<Self>) -> bool {
        let changed = self.refresh_places(cx);
        self.show_places(cx);
        if changed {
            cx.notify();
        }
        changed
    }

    /// M11ab: each terminal's card view shows its folder and branch in the composer, as last
    /// found (a shell's report, else the process's own).
    fn show_places(&self, cx: &mut Context<Self>) {
        for s in self.sessions.items() {
            let (folder, branch) = self.places.place(s.id);
            s.view.update(cx, |v, cx| v.set_place(folder, branch, cx));
        }
    }

    /// Terminal `id` said it is in another folder (a `cd`): its row, the status bar and its own
    /// box show it now, not at the next check. `here`: the folder, when it is on this Mac; kept
    /// for a terminal whose place no one looks up too (a pane beside the focused one).
    pub(crate) fn folder_said(&mut self, id: u64, here: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.places.frozen {
            return;
        }
        self.places.folder_moved(id);
        if here.is_some() {
            self.places.set_folder(id, here, Instant::now());
        }
        self.refresh_places(cx);
        self.show_places(cx);
        cx.notify();
    }

    /// The process id of `session`'s shell: the background service's as the service said it
    /// (`Resources::service_pid`).
    pub(crate) fn shell_pid(&self, session: &Session, cx: &App) -> Option<u32> {
        let view = session.view.read(cx);
        match view.daemon_id() {
            Some(id) => self.resources.service_pid(id),
            None => view.working_folder().1,
        }
    }

    /// Start the 1 s folder check (`check_folders`, at once, then every `CHECK`) unless it's
    /// running or nothing is wanted (`places_wanted`); it stops once nothing is, so a hidden
    /// or covered window is never woken. `render` calls it, so showing the window again starts
    /// it (the check itself runs after the frame, outside drawing).
    pub(crate) fn tick_folders(&mut self, cx: &mut Context<Self>) {
        if self.places.checking || !self.places_wanted(cx) {
            return;
        }
        self.places.checking = true;
        cx.spawn(async move |this, cx| {
            loop {
                let wanted = this
                    .update(cx, |this, cx| {
                        this.places.checking = this.places_wanted(cx);
                        if this.places.checking {
                            this.check_folders(cx);
                        }
                        this.places.checking
                    })
                    .unwrap_or(false);
                if !wanted {
                    break;
                }
                cx.background_executor().timer(CHECK).await;
            }
        })
        .detach();
    }

    /// Start the places' 5 s refresh unless it's running or nothing is wanted (`places_wanted`);
    /// it stops once nothing is, so a hidden or covered window is never woken. `render` calls
    /// it, so showing the window or the sidebar again starts it.
    pub(crate) fn tick_places(&mut self, cx: &mut Context<Self>) {
        if self.places.ticking || !self.places_wanted(cx) {
            return;
        }
        self.places.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                let wanted = this
                    .update(cx, |this, cx| {
                        this.places.ticking = this.places_wanted(cx);
                        if this.places.ticking && this.refresh_places(cx) {
                            cx.notify();
                        }
                        this.places.ticking
                    })
                    .unwrap_or(false);
                if !wanted {
                    break;
                }
            }
        })
        .detach();
    }
}

#[cfg(test)]
#[path = "workspace_git_tests.rs"]
mod tests;
