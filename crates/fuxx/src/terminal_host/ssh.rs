//! M10b: SSH sessions in the workspace. Opening one (the host checked, then its ssh settings
//! read off the UI thread, and `ssh` run as the pane's program), holding the pane when the
//! connection fails (ssh exits 255) with a reconnect line, and reconnecting it in place (Enter,
//! or with tmux a timer). Must not: hold a rule of a connection (`fuxx_term::ssh_session` does), group by host
//! (`groups`), or save (`restore`).

use crate::status_change::Standing;
use fuxx_terminal_ui::layout::{TerminalData, TerminalLayout};
use fuxx_ui::components::popup;
use fuxx_workspace::overlay::Overlay;
use gpui::AnyElement;
use std::time::{Duration, Instant};

use gpui::{Context, Entity, EntityId, Focusable, Task, Window, prelude::*};

use crate::restore::{Launch, SavedSession};
use crate::workspace::{At, Opened, Session, Workspace};
use crate::workspace_daemon::open_refusal;
use fuxx_term::ssh_hosts;
use fuxx_term::ssh_session::{
    Held, drop_is_news, held_screen, reconnect_delay, session_target, ssh_program, was_up,
};
use fuxx_term::ssh_target::{self, SshTarget};
use fuxx_term::status::Status;
use fuxx_terminal_ui::host_picker::{HostPicker, HostPickerEvent};
use fuxx_terminal_ui::view::TerminalView;
use fuxx_wire::events::{Event, Subject};
use fuxx_workspace::model::split_tree::Axis;
use fuxx_workspace::model::{PaneId, Placed, WorkspaceId};

/// A held SSH session (M10b): its screen stays, with the reconnect line.
pub(crate) struct Disconnected {
    /// With tmux, the automatic reconnect; dropped (the pane closed, or it reconnected),
    /// it never fires.
    _timer: Option<Task<()>>,
    /// Why it is held (shown again if a reconnect can't start).
    held: Held,
    /// A reconnect is under way (so Enter and the timer don't both start one).
    reconnecting: bool,
    /// That reconnect is the timer's: whatever has the focus keeps it.
    auto: bool,
}

/// Where an SSH session opens: a workspace of its own, a pane beside (Row) or under (Column)
/// session `of`'s, a tab in session `of`'s pane, or in place of session `index` (a reconnect:
/// same tab, name and group).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    New,
    Split {
        of: PaneId,
        axis: Axis,
    },
    Tab {
        of: usize,
    },
    /// At the end of this pane's bar (its terminals may be gone).
    InPane(PaneId),
    Replace(usize),
}

/// A saved SSH session about to be started again: its host checked and trimmed as a typed
/// one is, and its tmux name kept (made if missing). Err: the host is refused, so it isn't
/// started. A local session passes as it is.
pub(crate) fn check_restored(launch: &mut Launch) -> Result<(), String> {
    let Some(target) = &launch.saved.ssh else {
        return Ok(());
    };
    let host = ssh_target::validate_host(&target.host)
        .map_err(|why| format!("saved host {:?}: {why}", target.host))?;
    let checked = SshTarget {
        host,
        ..target.clone()
    };
    launch.saved.ssh = Some(session_target(checked, false));
    Ok(())
}

/// `launches` (each with its place in the sessions file) without the SSH ones whose saved host
/// is refused (`check_restored`), and why each of those was.
pub(crate) fn checked_launches(
    launches: Vec<(usize, Launch)>,
) -> (Vec<(usize, Launch)>, Vec<String>) {
    let mut refused = Vec::new();
    let kept = launches
        .into_iter()
        .filter_map(|(i, mut launch)| match check_restored(&mut launch) {
            Ok(()) => Some((i, launch)),
            Err(why) => {
                refused.push(why);
                None
            }
        })
        .collect();
    (kept, refused)
}

impl Overlay<Workspace> for Entity<HostPicker> {
    fn render(
        ws: &mut Workspace,
        _: &mut Window,
        _: &mut Context<Workspace>,
    ) -> Option<AnyElement> {
        let open = ws.overlay.get::<Self>()?.clone();
        Some(popup::top_centre(open).into_any_element())
    }
}

impl Workspace {
    /// A reconnected SSH session takes the place of the held one (by view `old`): its tab (so
    /// its pane and workspace), its name, note and progress. Scripts see the old one close and
    /// the new one open in the same place. False if `old` is gone (its tab was closed
    /// meanwhile).
    pub(crate) fn replace_session(
        &mut self,
        old: EntityId,
        session_id: u64,
        view: Entity<TerminalView>,
        saved: SavedSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(index) = self.sessions.position(|s| s.view.entity_id() == old) else {
            return false;
        };
        let old_id = self.sessions.items()[index].id;
        // Its tab shows the new terminal (the old one ends as its view is dropped below). With
        // no tab, or the new one shown already (never, by the model's rules), it isn't placed,
        // so the caller ends it rather than leave it running unseen.
        let swapped = self
            .model
            .terminal_tab(old_id)
            .and_then(|tab| self.model.set_data(tab, TerminalData::boxed(session_id)));
        if swapped.is_none() {
            eprintln!("[fuxx] ssh: s{old_id}'s tab couldn't take s{session_id}");
            return false;
        }
        let old_session = &self.sessions.items()[index];
        // Enter asked for it, or the pane had the focus: the new view takes it. A timer's try
        // leaves it where it is (another pane, the host picker, a rename box).
        let take_focus = old_session.disconnected.as_ref().is_none_or(|d| !d.auto)
            || old_session.view.focus_handle(cx).is_focused(window);
        self.emit(&Event::Closed, Some(index));
        self.check_waits(&[Subject::Terminal(old_id)], cx);
        let subscription = cx.subscribe_in(&view, window, Self::on_terminal_event);
        if take_focus {
            view.focus_handle(cx).focus(window, cx);
        }
        let Some(session) = self.sessions.get_mut(index) else {
            return false;
        };
        idle_on_reconnect(
            &mut session.activity,
            session.standing.status,
            session.standing.since.elapsed(),
            fuxx_base::clock::now(),
        );
        // Dropping the held session's view (and with it its timer).
        *session = Session {
            id: session_id,
            view,
            standing: Standing::new(Status::Idle),
            question: None,
            title: None,
            name: saved.name,
            project: saved.project,
            preset: saved.preset,
            note: session.note.take(),
            progress: session.progress.take(),
            activity: std::mem::take(&mut session.activity),
            lost: false,
            ssh: saved.ssh,
            launched: None,
            command: None,
            done_bannered: false,
            end_told: false,
            disconnected: None,
            retries: session.retries,
            opened_at: Instant::now(),
            reconnected: true,
            _subscription: subscription,
        };
        self.sync();
        let index = self.index_of(session_id).unwrap_or(index);
        self.emit(&Event::Opened, Some(index));
        // The background service's new session hasn't had the note and progress.
        self.push_meta(index, cx);
        self.note_active(cx);
        true
    }

    /// Open an SSH session to `target` (M10b) at `place`. The host is checked first; then, off
    /// the UI thread, its ssh settings are read, the shared connection is checked and the host
    /// is recorded as recent; then the pane runs `ssh` itself (no project; grouped by host). A
    /// bad host, or a session the background service refuses, is said in the sidebar notice.
    pub(crate) fn open_ssh(
        &mut self,
        target: SshTarget,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_ssh_then(target, place, None, window, cx);
    }

    /// `open_ssh`, then `then` with the new session's id (`None`: it didn't start).
    pub(crate) fn open_ssh_then(
        &mut self,
        target: SshTarget,
        place: Place,
        then: Option<Opened>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let not_opened = |this: &mut Self, then: Option<Opened>, window: &mut Window, cx| {
            if let Some(then) = then {
                then(this, None, window, cx);
            }
        };
        // A new session gets its own tmux name; a reconnect keeps the one it has.
        let fresh = !matches!(place, Place::Replace(_));
        let target = match ssh_target::validate_host(&target.host) {
            Ok(host) => session_target(SshTarget { host, ..target }, fresh),
            Err(why) => {
                self.ssh_failed(&why, cx);
                return not_opened(self, then, window, cx);
            }
        };
        let (at, name) = match place {
            Place::New => (At::New, None),
            Place::Split { of, axis } => (At::Split(axis, of), None),
            Place::Tab { of } => (self.pane_of(of).map_or(At::New, At::Tab), None),
            Place::InPane(pane) => (At::Tab(pane), None),
            Place::Replace(index) => match self.sessions.items().get(index) {
                Some(old) => (At::Replace(old.view.entity_id()), old.name.clone()),
                None => return not_opened(self, then, window, cx),
            },
        };
        if let Some(why) = open_refusal(self.service.link(), self.restoring) {
            eprintln!("[fuxx] session: not started, {why}");
            return not_opened(self, then, window, cx);
        }
        let launch = Launch {
            saved: SavedSession {
                name,
                ssh: Some(target.clone()),
                ..Default::default()
            },
            run_preset: false,
        };
        let recent = fuxx_base::paths::home().map(|home| ssh_hosts::recent_path(&home));
        let program = cx.background_spawn(async move { ssh_program(&target, recent.as_deref()) });
        cx.spawn_in(window, async move |this, cx| {
            let program = program.await;
            this.update_in(cx, |this, window, cx| {
                this.open_now(launch, at, Some(program), then, window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// File → New SSH Workspace…: open the host picker with the recent hosts and those in
    /// `~/.ssh/config`, and put the typing there. Already open: back to its box.
    pub(crate) fn open_host_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(picker) = self.overlay.get::<Entity<HostPicker>>() {
            picker.focus_handle(cx).focus(window, cx);
            return;
        }
        let (recent, hosts) = match fuxx_base::paths::home() {
            Some(home) => (
                ssh_hosts::load_recent(&ssh_hosts::recent_path(&home)),
                ssh_hosts::config_hosts(&home.join(".ssh").join("config"), &home),
            ),
            None => (Vec::new(), Vec::new()),
        };
        self.close_overlay();
        let picker = cx.new(|cx| HostPicker::new(recent, hosts, window, cx));
        cx.subscribe_in(&picker, window, Self::on_host_picker_event)
            .detach();
        picker.focus_handle(cx).focus(window, cx);
        self.overlay.open(picker);
        cx.notify();
    }

    /// The picker chose a host (a new session to it, as its own layout) or was closed; either
    /// way it goes and the typing returns to the terminal.
    fn on_host_picker_event(
        &mut self,
        picker: &Entity<HostPicker>,
        event: &HostPickerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A picker already closed can still report losing focus: ignore it.
        if self.overlay.get() != Some(picker) {
            return;
        }
        self.overlay.close();
        if let HostPickerEvent::Open(target) = event {
            let origin = self.origin_here().on_host(target.clone());
            self.open_workspace_page(origin, window, cx);
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    /// An SSH session couldn't open (`why`): logged, and said at the foot of the sidebar.
    pub(crate) fn ssh_failed(&mut self, why: &str, cx: &mut Context<Self>) {
        self.note_ssh_failed(why);
        cx.notify();
    }

    /// `ssh_failed` for the caller to redraw.
    pub(crate) fn note_ssh_failed(&mut self, why: &str) {
        eprintln!("[fuxx] ssh: session not started: {why}");
        self.service
            .say(Some(format!("SSH session not started: {why}")));
    }

    /// The active session's SSH target, if it is an SSH session (a New Tab page's: where it came from; another tab's: its
    /// workspace's host).
    pub(crate) fn active_ssh(&self) -> Option<SshTarget> {
        if let Some(session) = self.sessions.active() {
            return session.ssh.clone();
        }
        match self.focused_page_origin() {
            Some(page) => page.ssh.clone(),
            None => self.host_of(self.model.focused_workspace()?),
        }
    }

    /// The host workspace `ws` is on: its first SSH terminal's; with no terminal in it, the one it was made on, reached as
    /// it last was.
    pub(crate) fn host_of(&self, ws: WorkspaceId) -> Option<SshTarget> {
        let terminals = self.model.terminals(ws);
        if !terminals.is_empty() {
            let mut here = self.sessions.items().iter();
            return here.find_map(|s| s.ssh.clone().filter(|_| terminals.contains(&s.id)));
        }
        match self.model.workspace(ws)?.home.as_ref()? {
            Placed::Host(host) => {
                let used = self.places.host(host).cloned();
                Some(used.unwrap_or_else(|| self.target_for(host)))
            }
            Placed::Folder(_) | Placed::Ungrouped => None,
        }
    }

    /// The host the workspace of `pane` is on (`host_of`).
    pub(crate) fn host_around(&self, pane: PaneId) -> Option<SshTarget> {
        let shown = self.model.pane(pane)?.active;
        self.host_of(self.model.locate(shown)?.0)
    }

    /// How to reach `host`: as the first session to it does (its tmux option), else as it last was, else plainly.
    pub(crate) fn target_for(&self, host: &str) -> SshTarget {
        let mut sessions = self.sessions.items().iter();
        let known = sessions.find_map(|s| s.ssh.clone().filter(|t| t.host == host));
        let known = known.or_else(|| self.places.host(host).cloned());
        known.unwrap_or_else(|| SshTarget {
            host: host.to_string(),
            tmux: false,
            tmux_name: None,
        })
    }

    /// SSH session `index`'s connection failed (ssh exited 255), or ssh failed early (`held`):
    /// it stays, with its screen and the reconnect line, and its ring shows done. Only the
    /// first drop of a run notifies (`drop_is_news`). After a drop, with tmux, it reconnects by
    /// itself after a wait that grows with each try in a row (the remote programs are there to
    /// come back to).
    pub(crate) fn hold(
        &mut self,
        index: usize,
        held: Held,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.sessions.get_mut(index) else {
            return;
        };
        // The program is gone: no command runs.
        session.command = None;
        let Some(host) = session.ssh.as_ref().map(|t| t.host.clone()) else {
            return;
        };
        // Up a while (printing since its first output) starts the waits over.
        let up = was_up(session.view.read(cx).first_output().map(|t| t.elapsed()));
        if up {
            session.retries = 0;
        }
        let news = drop_is_news(session.reconnected, up);
        match held {
            Held::Dropped => eprintln!("[fuxx] ssh: s{} disconnected from {host}", session.id),
            Held::Ended(code) => {
                eprintln!(
                    "[fuxx] ssh: s{} to {host} ended early (exit {code})",
                    session.id
                )
            }
        }
        self.await_reconnect(index, held, window, cx);
        self.set_status(index, Status::Done, news, cx);
        // Its background-service session has ended: one fewer keeps running.
        self.sync_quit_title(cx);
    }

    /// Show held session `index`'s reconnect line and, after a drop with tmux, start the wait
    /// for the next automatic try (its length from the tries so far).
    fn await_reconnect(
        &mut self,
        index: usize,
        held: Held,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.sessions.get_mut(index) else {
            return;
        };
        let Some(target) = session.ssh.clone() else {
            return;
        };
        let wait = (target.tmux && held == Held::Dropped).then(|| reconnect_delay(session.retries));
        let view = session.view.entity_id();
        let timer = wait.map(|wait| {
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(wait).await;
                this.update_in(cx, |this, window, cx| {
                    if let Some(i) = this.sessions.position(|s| s.view.entity_id() == view) {
                        this.reconnect_ssh(i, true, window, cx);
                    }
                })
                .ok();
            })
        });
        // Replacing an earlier wait drops (cancels) it.
        session.disconnected = Some(Disconnected {
            _timer: timer,
            held,
            reconnecting: false,
            auto: false,
        });
        let text = held_screen(&target.host, held, wait.map(|w| w.as_secs()));
        session.view.update(cx, |view, cx| view.hold(&text, cx));
    }

    /// Reconnect held SSH session `index` in place (Enter, or the tmux timer when `auto`):
    /// same pane, name, group, host, option and tmux session, on a fresh screen. If it can't
    /// start, the pane stays held: the line is shown again and, with tmux, the next try waits.
    pub(crate) fn reconnect_ssh(
        &mut self,
        index: usize,
        auto: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.sessions.get_mut(index) else {
            return;
        };
        let Some(target) = session.ssh.clone() else {
            return;
        };
        let Some(held) = session.disconnected.as_mut().filter(|d| !d.reconnecting) else {
            return;
        };
        held.reconnecting = true;
        held.auto = auto;
        let reason = held.held;
        session.retries = if auto {
            session.retries.saturating_add(1)
        } else {
            0
        };
        let view = session.view.entity_id();
        let failed: Opened = Box::new(move |this, id, window, cx| {
            if id.is_none()
                && let Some(i) = this.sessions.position(|s| s.view.entity_id() == view)
            {
                this.await_reconnect(i, reason, window, cx);
            }
        });
        self.open_ssh_then(target, Place::Replace(index), Some(failed), window, cx);
    }
}

/// A reconnect rebuilds the session at Idle, keeping its log: from another status that is a
/// real change, logged with how long the old status `lasted`.
fn idle_on_reconnect(
    log: &mut crate::activity::ActivityLog,
    old: Status,
    lasted: Duration,
    now: std::time::SystemTime,
) {
    if old != Status::Idle {
        log.status(Status::Idle, lasted, None, now);
    }
}

#[cfg(test)]
#[path = "ssh_tests.rs"]
mod tests;
