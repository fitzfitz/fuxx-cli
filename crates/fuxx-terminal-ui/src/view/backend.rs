//! Where the view's terminal runs: started here, or a session of the background service, held after an SSH drop, and
//! what its owner reads of it. Must not: handle input.

use super::TerminalView;
use alacritty_terminal::term::TermMode;
use fuxx_term::command_name::CommandMark;
use fuxx_term::daemon_client::DaemonClient;
use fuxx_term::grid::TextScope;
use fuxx_term::pty;
use fuxx_term::term_dims::TermDims;
use fuxx_term::terminal::TerminalCore;
use fuxx_ui::theme::ActiveTheme;
use gpui::{App, Context, Entity, prelude::*};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

impl TerminalView {
    /// Start `program` (argv, run directly), or a login shell when `None`, in `cwd` (else home),
    /// and wrap it in a new view entity (not focused: the workspace focuses the active pane).
    /// `startup` is typed into the shell right after it starts, with Enter (ignored with a
    /// `program`); `env` is applied to the environment.
    pub fn spawn(
        cx: &mut App,
        program: Option<Vec<String>>,
        cwd: Option<&Path>,
        startup: Option<&str>,
        env: &pty::ShellEnv,
    ) -> Result<Entity<Self>, String> {
        let (tx, rx) = futures::channel::mpsc::unbounded();
        // 80x24 until the first paint measures the real size and resizes.
        let theme = cx.theme().term_colors();
        let core = TerminalCore::spawn(
            pty::command(program.as_deref(), cwd, env),
            TermDims { cols: 80, rows: 24 },
            tx,
            theme,
        )?;
        if let Some(cmd) = startup.filter(|_| program.is_none()) {
            // The shell reads this as typed-ahead input once it is up.
            core.write(format!("{cmd}\r").as_bytes());
        }
        let integrated = fuxx_term::shell_integration::integrated_in(env);
        Ok(cx.new(|cx| {
            let mut view = Self::new(core, rx, cx);
            view.integration = Some(integrated);
            view
        }))
    }

    /// Whether its zsh started with fuxx's marks (M11ab's card view needs them).
    pub fn integrated(&self) -> bool {
        self.integration == Some(true)
    }

    /// A view of daemon session `id` (Daemon backend). It never waits on the daemon. For a new
    /// session, get the id with `DaemonClient::create_in_background` first (its `startup` is
    /// typed in by the daemon); for adoption (Task 7), from `list`.
    pub fn attach_daemon(
        cx: &mut App,
        client: Arc<DaemonClient>,
        id: u64,
    ) -> Result<Entity<Self>, String> {
        let (tx, rx) = futures::channel::mpsc::unbounded();
        let theme = cx.theme().term_colors();
        let core = TerminalCore::attach_daemon(client, id, tx, theme).map_err(|e| e.to_string())?;
        Ok(cx.new(|cx| Self::new(core, rx, cx)))
    }

    /// `attach_daemon` without the session's screen yet: it comes on `attach` (reopening fuxx,
    /// M10a; only the sessions shown attach at once).
    pub fn adopt_daemon(
        cx: &mut App,
        client: Arc<DaemonClient>,
        id: u64,
    ) -> Result<Entity<Self>, String> {
        let (tx, rx) = futures::channel::mpsc::unbounded();
        let theme = cx.theme().term_colors();
        let core = TerminalCore::adopt_daemon(client, id, tx, theme).map_err(|e| e.to_string())?;
        Ok(cx.new(|cx| Self::new(core, rx, cx)))
    }

    /// Fetch an adopted session's screen; true if this call asked for it (once per view).
    pub fn attach(&self) -> bool {
        self.core.attach()
    }

    /// End the session in the daemon (Daemon backend; its `Exited` follows, and input it hasn't
    /// delivered yet is discarded). Local: nothing, dropping the view ends the child.
    pub fn close(&self) {
        self.core.close();
    }

    /// Whether the screen can be read (a daemon session's first snapshot has landed).
    pub fn is_drawn(&self) -> bool {
        self.core.is_drawn()
    }

    /// The Daemon backend's queue to the daemon (to let it go out before quitting).
    pub fn pump_queue(&self) -> Option<fuxx_term::terminal::PumpQueue> {
        self.core.pump_queue()
    }

    /// Tell the daemon the session's name, note and progress (Daemon backend; Local: nothing).
    pub fn set_meta(&self, meta: fuxx_wire::daemon::SetMeta) {
        self.core.set_meta(meta);
    }

    /// Whether this view's session goes through `client` (that very connection).
    pub fn uses_client(&self, client: &Arc<DaemonClient>) -> bool {
        self.core.uses_client(client)
    }

    /// The daemon session this view shows; `None` on the Local backend.
    pub fn daemon_id(&self) -> Option<u64> {
        self.core.daemon_id()
    }

    /// Whether this view works out the status itself (Local, still connected). On the Daemon
    /// backend the daemon does, and its `Status` arrives as `TermEvent::Status`.
    pub(super) fn tracks_status(&self) -> bool {
        self.core.daemon_id().is_none() && !self.disconnected
    }

    /// Hold the pane after an SSH disconnect: write `text` (the screen reset and reconnect
    /// line) into the screen only, and from now on drop input; Enter emits `Reconnect`.
    pub fn hold(&mut self, text: &str, cx: &mut Context<Self>) {
        self.disconnected = true;
        self.core.show_local(text);
        // The program is gone: what ran is not known any more.
        self.command_marked(CommandMark::Unknown, cx);
    }

    /// Whether this pane is one of several in a split (less padding). Read when the view renders,
    /// which for a pane on screen is in the same frame as the workspace render that sets it.
    /// True when it changed (the workspace then draws the pane afresh, past its cache).
    pub fn set_split(&self, split: bool) -> bool {
        self.split.replace(split) != split
    }

    /// When the program first printed (`TerminalCore::first_output`).
    pub fn first_output(&self) -> Option<Instant> {
        self.core.first_output()
    }

    /// Where the program works: the folder it last reported (OSC 7), and its process id (a
    /// local terminal's; see `TerminalCore`).
    pub fn working_folder(&self) -> (Option<fuxx_term::detector::CwdReport>, Option<u32>) {
        (self.core.reported_cwd(), self.core.pid())
    }

    /// The terminal's text (see `grid::TextScope`).
    pub fn text(&self, scope: TextScope) -> String {
        self.core.text(scope)
    }

    /// The last `n` non-blank lines of the live screen (what the status heuristics read).
    pub fn tail_text(&self, n: usize) -> String {
        self.core.tail_text(n)
    }

    /// Whether the program wants application-cursor arrow keys.
    pub fn app_cursor(&self) -> bool {
        self.core.mode().contains(TermMode::APP_CURSOR)
    }
}
