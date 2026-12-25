//! Agent tabs in the workspace (M11aa Task 8): the views (`AgentTab`) and the Workspace's mirror
//! of each (`AgentSlot`, R1), launching a provider preset as a shell and an agent tab side by
//! side (R6), the pane `···` menu's New ⟨Label⟩ Tab, closing (asking when busy), Rename, and
//! "Open in classic view" (R13: the tab's own process pauses; it comes back with `--resume`
//! only when you next send from it, and never while the classic terminal still runs it).
//!
//! The chrome rules it keeps (M11p, the plan's Global Constraints):
//! - `ensure_agent_tabs` runs in `render` only as `make_missing_views` does: it makes views and
//!   inserts slots; a new slot is Idle, which no part draws differently.
//! - What the chrome shows of an agent tab (its title, badge, status) is the model's or the
//!   slot's; the slot is written only in `on_agent_event` (outside drawing), which notifies.
//!
//! Task 9: an agent tab's status reaches the chrome as a terminal's does (`set_agent_status`:
//! its tab's mark, its row, ages, the 🔔 list, sound and banner, Activity); a row is about the
//! most urgent of its terminals and agent tabs (`row_winner`, R3).
//!
//! `launch_plan_for`, `agent_row_label`, `after_classic` and `row_winner` are pure and tested.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};

use gpui::{
    App, Context, Div, Entity, FontWeight, PromptLevel, SharedString, Window, div, prelude::*, px,
};

use crate::activity::{ActivityLog, clock_hm};
use crate::agent_tab::{AgentTab, AgentTabEvent, Attachment, attachable};
use crate::block_view::{self, BlockDrag};
use crate::code_ask::{AskTo, CodeRef};
use crate::edit_ledger_global::agent_mark_for;
use crate::edit_notes::{self, EditNote, Light, LightKind, Note, anchor_in};
use crate::groups;
use crate::layout_model::{PaneId, TabId, TabKind, WorkspaceId};
use crate::notification_list;
use crate::notifier;
use crate::restore::{Launch, SavedSession};
use crate::split_tree::Axis;
use crate::workspace::{At, Opened, Workspace};
use fuxx_agent::presets::{self, Preset};
use fuxx_agent::providers::{self, Provider, Start};
use fuxx_term::procs::{self, Foreground, Proc};
use fuxx_term::status::Status;
use fuxx_text::edit_ledger;
use fuxx_text::live_lines::AgentMark;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::text;
use fuxx_wire::events::Event;

/// Past `TERM_GRACE`, how much longer "Open in classic view" waits for the tab's process to be
/// reaped before it gives up (the classic view doesn't open: never two writers).
const REAP_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

/// Where a send from a tab whose classic view is opening says the conversation runs.
const OPENING: &str = "its classic view, which is opening";

/// What "Open in classic view" says when it is ignored because a send's holder check runs.
pub const CHECKING_NOTICE: &str = "Checking the conversation — try again in a moment.";

/// An unknown provider's badge and its colour (a restored tab whose agent fuxx no longer has).
const UNKNOWN_BADGE: &str = "?";
const UNKNOWN_RGB: u32 = 0x6b6b6b;

/// The Workspace's mirror of one agent tab (R1): the view, and what the chrome shows of it.
/// Chrome code reads this (and the model), never the view.
pub(crate) struct AgentSlot {
    pub view: Entity<AgentTab>,
    /// `aN`, from `Workspace::next_agent_id` (starts at 1).
    pub id: u64,
    /// The provider's label; an unknown provider: its name.
    pub label: SharedString,
    pub badge: &'static str,
    pub badge_rgb: u32,
    /// The provider's logo (spec B-A), drawn in place of the badge.
    pub logo: Option<crate::logos::Logo>,
    /// Its provider is known: it takes a dropped command block (an error tab has nothing to
    /// send one to).
    pub attachable: bool,
    /// Its status as the tab last told it (`set_agent_status`), and since when.
    pub status: Status,
    pub since: Instant,
    /// The Done pop on its tab's mark: its number and when (as a session's).
    pub pop: Option<(u64, Instant)>,
    /// While a permission waits: "⟨Label⟩ wants to run: ⟨what⟩" (its row's line, its banner).
    pub question: Option<String>,
    /// Its status changes, for the Activity panel while it is focused.
    pub activity: ActivityLog,
    /// Its agent's process ended after 5 quiet minutes (M11ba): its words read Idle.
    pub asleep: bool,
}

impl AgentSlot {
    /// The status its words say (sidebar row, tab tooltip, status bar): Idle while asleep; its
    /// marks, notifications and scripts keep `status`.
    pub(crate) fn shown_status(&self) -> Status {
        crate::agent_tab::idle::shown(self.status, self.asleep)
    }
}

/// What a workspace's sidebar row is about (R3): its terminal rollup's session (its place in the
/// session list), or one of its agent tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowWinner {
    Terminal(usize),
    Agent(TabId),
}

/// The most urgent of a workspace's terminal rollup and its agent tabs (`groups::urgency`); a tie
/// goes to the terminal, then to the first agent tab in reading order. None: neither.
pub fn row_winner(
    terminal: Option<(usize, Status)>,
    agents: &[(TabId, Status)],
) -> Option<RowWinner> {
    let mut best = terminal.map(|(i, status)| (RowWinner::Terminal(i), status));
    for &(tab, status) in agents {
        if best.is_none_or(|(_, b)| groups::urgency(status) > groups::urgency(b)) {
            best = Some((RowWinner::Agent(tab), status));
        }
    }
    best.map(|(winner, _)| winner)
}

/// How a preset is launched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchPlan {
    /// A terminal running the preset's command, as before M11aa.
    Classic,
    /// A plain shell, and the agent tab of this provider (its name) beside it (spec §1.4).
    ShellThenAgent(&'static str),
}

/// `ShellThenAgent` iff fuxx has a provider by the preset's name.
pub fn launch_plan_for(preset: &Preset) -> LaunchPlan {
    match presets::provider_for(preset) {
        Some(provider) => LaunchPlan::ShellThenAgent(provider.info().name),
        None => LaunchPlan::Classic,
    }
}

/// R11: the label a workspace's row takes from its first agent tab (`first_agent`, the
/// provider's label) when its named terminal has no name of its own (`terminal_named`: a name
/// you gave it, or a preset's).
pub fn agent_row_label(first_agent: Option<&str>, terminal_named: bool) -> Option<&str> {
    first_agent.filter(|_| !terminal_named)
}

/// What sending from an agent tab does after "Open in classic view" (R13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterClassic {
    Send,
    Respawn,
    Warn,
}

/// What sending from an agent tab does: running → Send; `stopped` (paused for the classic view,
/// or asleep, M11ba) and something else `held` it → Warn (a Notice saying where, the text stays
/// in the composer); stopped and nothing holds it → Respawn on the conversation, then send.
pub fn after_classic(stopped: bool, held: bool) -> AfterClassic {
    match (stopped, held) {
        (false, _) => AfterClassic::Send,
        (true, true) => AfterClassic::Warn,
        (true, false) => AfterClassic::Respawn,
    }
}

/// Who else has a conversation open, as one `ps` table shows it (R13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// No other process runs it: the tab may start its own.
    Free,
    /// Another process runs it (or the classic terminal is still starting it).
    Held,
    /// `ps` failed: unknown, so the tab never starts a second writer on it.
    Unchecked,
    /// Another fuxx tab has it open (M11ba: no two fuxx tabs on one session).
    FuxxTab,
}

/// How long after "Open in classic view" its terminal counts as running the agent whatever
/// `ps` says (the provider's typed resume command may not have started yet).
pub const CLASSIC_START: std::time::Duration = std::time::Duration::from_secs(5);

/// The tab's classic view, as the holder check knows it (R13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Classic {
    /// None open (or its terminal has gone).
    Closed,
    /// Opening, or opened less than `CLASSIC_START` ago: its agent may not run yet, so it
    /// holds the conversation whatever `ps` says.
    Starting,
    /// Open in a terminal of this Mac whose shell (this pid) fuxx knows: it holds the
    /// conversation while that program is in front of the shell (whatever its arguments).
    Shell(u32),
    /// Open in a terminal whose shell fuxx can't see (a background-service one). What runs
    /// there may not show the conversation in its arguments (typed without it, or hidden: see
    /// the provider's `conversation_in_args`), so any live process of that program may be it,
    /// except one naming another conversation and fuxx's own agents (the groups they lead).
    Blind(Vec<u32>),
}

/// Whether conversation `id` of `provider` is held by another process in `table` (`None`: `ps`
/// failed → `Unchecked`): a live process of that program with the id among its arguments
/// (`classic_argv` always puts it there; or as the provider reads its arguments,
/// `conversation_in_args`, e.g. a flag's `=` form), not of the tab's own process groups (`own`: the
/// groups of the processes it started, each its own group's leader); or the tab's classic view
/// (`classic`) may run it.
/// Whether process `p` is `provider`'s agent on conversation `id` (its id in the arguments).
pub(crate) fn runs_conversation(p: &Proc, provider: &dyn Provider, id: &str) -> bool {
    !p.is_zombie()
        && procs::program_name(&p.args) == provider.program()
        && (p.args.split_whitespace().any(|word| word == id)
            || provider.conversation_in_args(&p.args).as_deref() == Some(id))
}

pub fn conversation_holder(
    table: Option<&[Proc]>,
    provider: &dyn Provider,
    id: &str,
    own: &[u32],
    classic: &Classic,
) -> Holder {
    let Some(table) = table else {
        return Holder::Unchecked;
    };
    let not_in = |p: &Proc, groups: &[u32]| !groups.contains(&p.pgid) && !groups.contains(&p.pid);
    let program = provider.program();
    let runs_it =
        |p: &&Proc| !p.is_zombie() && not_in(p, own) && procs::program_name(&p.args) == program;
    let with_id = table
        .iter()
        .any(|p| not_in(p, own) && runs_conversation(p, provider, id));
    let in_classic = match classic {
        Classic::Closed => false,
        Classic::Starting => true,
        Classic::Shell(shell) => matches!(procs::foreground(table, *shell),
            Foreground::Program(args) if procs::program_name(&args) == program),
        Classic::Blind(agents) => table.iter().filter(runs_it).any(|p| {
            not_in(p, agents)
                && provider
                    .conversation_in_args(&p.args)
                    .is_none_or(|other| other == id)
        }),
    };
    if with_id || in_classic {
        Holder::Held
    } else {
        Holder::Free
    }
}

/// A terminal of this run, as the classic check sees it: the background-service session it is
/// (None: a local one) and its shell's pid, when fuxx knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeenTerminal {
    pub service: Option<u64>,
    pub shell: Option<u32>,
}

/// The tab's classic view as the holder check counts on it (R13), and the terminal of this run
/// that shows it (to name in a notice, to show again). `entry`: its `classic_of` note (the
/// terminal's id, and whether it opened moments ago); `saved`: the background-service session
/// saved with the tab; `seen`: a terminal of this run by id; `agents`: fuxx's own agents.
/// - Its terminal of this run opened moments ago → `Starting`.
/// - A saved session this run doesn't see as that service session (not in its list: the service
///   couldn't be reached, or adopting it failed; or only a local terminal of the same number)
///   → `Blind`, naming none: it may still run there.
/// - Else its terminal of this run (a saved id names only the service's session): its shell →
///   `Shell`; no shell fuxx knows → `Blind`; none (closed) → `Closed`.
pub fn classic_state(
    entry: Option<(u64, bool)>,
    saved: Option<u64>,
    seen: impl Fn(u64) -> Option<SeenTerminal>,
    agents: Vec<u32>,
) -> (Classic, Option<u64>) {
    // This run's terminal `id`, never a local one that only shares the saved session's number.
    let found = |id: u64| seen(id).filter(|t| saved != Some(id) || t.service == Some(id));
    if let Some((id, true)) = entry
        && found(id).is_some()
    {
        return (Classic::Starting, Some(id));
    }
    if let Some(session) = saved
        && found(session).is_none()
    {
        return (Classic::Blind(agents), None);
    }
    let Some((id, terminal)) = entry
        .map(|(id, _)| id)
        .or(saved)
        .and_then(|id| Some((id, found(id)?)))
    else {
        return (Classic::Closed, None);
    };
    let classic = match terminal.shell {
        Some(shell) => Classic::Shell(shell),
        None => Classic::Blind(agents),
    };
    (classic, Some(id))
}

/// How a restored agent tab learns, off the UI thread, which classic view its first check
/// counts on (`restored_classic`, asking the background service).
pub type ClassicProbe = Box<dyn FnOnce() -> Classic + Send>;

/// The classic view a restored agent tab's first check counts on (R13): its classic view's
/// background-service session (`saved`), while the service still has it running (`alive`: the
/// service's live session ids; None: it couldn't be asked, so it may) → `Blind` (fuxx's own
/// agents: `agents`); none saved, or that session gone → `Closed`.
pub fn restored_classic(saved: Option<u64>, alive: Option<&[u64]>, agents: Vec<u32>) -> Classic {
    match (saved, alive) {
        (None, _) => Classic::Closed,
        (Some(session), Some(alive)) if !alive.contains(&session) => Classic::Closed,
        (Some(_), _) => Classic::Blind(agents),
    }
}

/// Whether a send's holder check, answered after a wait, is stale: since it began, the tab's
/// classic view started opening (`opening`), or one opened (`before` → `now`, its
/// `classic_of` entry). Stale, it counts as held (its `ps` and its classic view are old).
pub fn classic_changed(
    opening: bool,
    before: Option<(u64, Instant)>,
    now: Option<(u64, Instant)>,
) -> bool {
    opening || before != now
}

/// What "Open in classic view" does after a look at the tab's own processes: open it once all
/// are reaped; keep waiting while one runs; past `deadline` with one still running, don't open
/// (the tab stays paused and says so): never two writers of one conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReapWait {
    Open,
    Wait,
    Refuse,
}

/// `ReapWait` from whether every process of the tab is reaped and whether the deadline passed.
pub fn reap_wait(reaped: bool, deadline_passed: bool) -> ReapWait {
    match (reaped, deadline_passed) {
        (true, _) => ReapWait::Open,
        (false, false) => ReapWait::Wait,
        (false, true) => ReapWait::Refuse,
    }
}

/// Whether a resumed tab starts paused instead of starting its process (it is held elsewhere,
/// or that couldn't be checked).
pub fn starts_paused(resuming: bool, holder: &Holder) -> bool {
    resuming && *holder != Holder::Free
}

/// The notice a paused tab shows when it won't start (`terminal`: the classic view's name).
pub fn held_notice(label: &str, holder: &Holder, terminal: Option<&str>) -> String {
    match (holder, terminal) {
        (Holder::FuxxTab, _) => crate::agent_tab::idle::fuxx_tab_notice(label),
        (Holder::Unchecked, _) => format!(
            "Couldn't check whether {label} still runs this conversation elsewhere — send again to retry"
        ),
        (_, Some(terminal)) => format!(
            "{label} is still running this conversation in {terminal} — quit it there first"
        ),
        (_, None) => format!(
            "{label} is still running this conversation in another terminal — quit it there first"
        ),
    }
}

/// The notice of a tab whose own process didn't stop in time for its classic view, which
/// didn't open then (it stays paused).
pub fn not_stopped_notice(label: &str) -> String {
    format!("{label} didn't stop in time, so the classic view didn't open — try again")
}

/// The command the classic view types into its shell for conversation `id`: the provider's
/// resume command (`classic_argv`), only when `id` has the provider's id shape
/// (`is_conversation_id`); else None, and nothing is typed.
pub fn classic_command(provider: &dyn Provider, id: &str) -> Option<String> {
    provider
        .is_conversation_id(id)
        .then(|| provider.classic_argv(id).join(" "))
}

/// The notice of a classic view refused for an id not of the provider's shape.
pub fn bad_id_notice(label: &str) -> String {
    format!("{label}'s conversation id doesn't look right, so the classic view didn't open")
}

/// A provider's badge: `size` square, rounded, `rgb` filled, its letters in white.
pub(crate) fn agent_badge(badge: &'static str, rgb: u32, size: f32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded(px(4.0))
        .bg(hsla(alacritty_terminal::vte::ansi::Rgb {
            r: (rgb >> 16) as u8,
            g: (rgb >> 8) as u8,
            b: rgb as u8,
        }))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(text::META))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(gpui::white())
        .child(badge)
}

/// A provider's label, badge and colour by its name (an unknown one: its name, "?", grey).
pub(crate) fn provider_look(name: &str) -> (SharedString, &'static str, u32) {
    match providers::by_name(name) {
        Some(p) => {
            let info = p.info();
            (info.label.into(), info.badge, info.badge_rgb)
        }
        None => (name.to_string().into(), UNKNOWN_BADGE, UNKNOWN_RGB),
    }
}

/// The agent tab Ask goes to (M11ag): `last` (the one last used in the workspace) if it is listed
/// and attachable, else the first attachable one in reading order. `tabs` are the workspace's
/// agent tabs in `Model::agent_tabs` order; the flag is false for a tab that failed to start (a
/// tab still waiting for its view counts as attachable, so two quick Asks fill one new tab).
pub(crate) fn pick_agent_tab(tabs: &[(TabId, bool)], last: Option<TabId>) -> Option<TabId> {
    let ok = |tab: TabId| tabs.iter().any(|&(t, ok)| t == tab && ok);
    last.filter(|&tab| ok(tab))
        .or_else(|| tabs.iter().find(|&&(_, ok)| ok).map(|&(tab, _)| tab))
}

/// The agent the bar names and a new tab opens: the picked tab's provider, else the last agent
/// tab used anywhere, else Claude.
pub(crate) fn ask_agent(
    picked: Option<&'static str>,
    last_anywhere: Option<&'static str>,
) -> &'static str {
    picked.or(last_anywhere).unwrap_or("claude")
}

impl Workspace {
    /// Every agent tab of the model has its view and slot (a restored one, one just split in).
    /// A new view for the focused tab takes the keyboard. Render-safe (as `make_missing_views`):
    /// it only makes views and inserts slots; a new slot is Idle.
    pub(crate) fn ensure_agent_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let missing: Vec<(TabId, TabKind)> = self
            .model
            .workspaces()
            .iter()
            .flat_map(|w| &w.panes)
            .flat_map(|p| &p.tabs)
            .filter(|t| !self.agents.contains_key(&t.id))
            .filter(|t| matches!(t.kind, TabKind::Agent { .. }))
            .map(|t| (t.id, t.kind.clone()))
            .collect();
        let focused = self.model.focused_tab();
        let mut focus_it = false;
        for (tab, kind) in missing {
            self.make_agent_tab(tab, &kind, window, cx);
            focus_it |= Some(tab) == focused;
        }
        if focus_it {
            self.note_last_agent();
            self.tell_ask_targets(cx);
            self.focus_active(window, cx);
        }
    }

    /// The view and slot for agent tab `tab` (of `kind`), its events heard by `on_agent_event`.
    fn make_agent_tab(
        &mut self,
        tab: TabId,
        kind: &TabKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let TabKind::Agent { provider: name, .. } = kind else {
            return;
        };
        let provider = providers::by_name(name);
        let mut start = self.agent_start(kind, cx).unwrap_or_else(|| Start {
            env: Vec::new(),
            cwd: PathBuf::from("/"),
            resume: None,
            new_id: None,
            mode: None,
            model: None,
            effort: None,
            extra_args: Vec::new(),
            branch: None,
        });
        // It starts on its account (M11aw: the one it kept, else the active one; noted with it): its history, every
        // (re)start and its rewinds use it.
        let agent = provider.map_or(name.as_str(), |p| p.info().name);
        let account = crate::accounts::tab_start(self.model.agent_account(tab), agent, cx);
        start.env = account.env;
        if account.save && self.model.set_agent_account(tab, Some(account.id)) {
            self.save();
        }
        let name = name.clone();
        #[cfg(feature = "ui-shots")]
        let offline = self.agents_offline;
        #[cfg(not(feature = "ui-shots"))]
        let offline = false;
        // Its classic view in a background-service terminal, from before a restart (R13): its
        // checks count on that terminal (its first one, at boot, asks the service whether it
        // still runs).
        let saved = self.model.agent_classic(tab);
        if let Some(session) = saved {
            let opened = Instant::now()
                .checked_sub(CLASSIC_START)
                .unwrap_or_else(Instant::now);
            self.classic_of.entry(tab).or_insert((session, opened));
        }
        let client = self.service.client();
        let classic: ClassicProbe = Box::new(move || {
            let alive = saved.and(client).and_then(|c| c.list().ok()).map(|list| {
                list.iter()
                    .filter(|s| s.alive)
                    .map(|s| s.id)
                    .collect::<Vec<_>>()
            });
            restored_classic(
                saved,
                alive.as_deref(),
                fuxx_agent::agent_process::started_pids(),
            )
        });
        let view = cx.new(|cx| match provider {
            // The scenes never start an agent: the tab is fed decoded events (R12).
            #[cfg(feature = "ui-shots")]
            Some(provider) if offline => AgentTab::for_shots(provider, start, window, cx),
            _ => {
                let _ = offline;
                AgentTab::new(provider, name.clone(), start, classic, window, cx)
            }
        });
        // Its status mark turns with every other mark on screen.
        let clock = self.clock.clone();
        view.update(cx, |view, cx| view.use_clock(&clock, cx));
        cx.subscribe_in(&view, window, move |this, _, event, window, cx| {
            this.on_agent_event(tab, event, window, cx)
        })
        .detach();
        // A fork's seed (batch 3, chore 2): before its history is read and its process starts.
        if let Some((seed, source)) = self.pending_forks.remove(&tab) {
            view.update(cx, |view, cx| view.seed_fork(seed, source, cx));
        }
        // Code chips Ask left while the view was not made yet (`attach` keeps one chip per place).
        if let Some(chips) = self.pending_chips.remove(&tab) {
            view.update(cx, |view, cx| {
                for chip in chips {
                    view.attach(chip, cx);
                }
            });
        }
        let (label, badge, badge_rgb) = provider_look(&name);
        let id = self.next_agent_id;
        self.next_agent_id += 1;
        // Before its boot task starts the process: its programs' auto-opens land beside it.
        let socket = self.socket.clone();
        view.update(cx, |view, _| view.set_link_caller(socket, id));
        self.agents.insert(
            tab,
            AgentSlot {
                view,
                id,
                label,
                badge,
                badge_rgb,
                logo: provider.and_then(|p| p.info().logo),
                attachable: provider.is_some(),
                status: Status::Idle,
                since: Instant::now(),
                pop: None,
                question: None,
                activity: ActivityLog::default(),
                asleep: false,
            },
        );
    }

    /// How agent tab `kind` starts: in its folder, resuming its conversation, in its mode, with
    /// the extra arguments of today's preset of its provider's name (none without one).
    pub(crate) fn agent_start(&self, kind: &TabKind, cx: &App) -> Option<Start> {
        let TabKind::Agent {
            provider,
            cwd,
            conversation,
            mode,
            model,
            effort,
            ..
        } = kind
        else {
            return None;
        };
        let extra_args = cx
            .global::<crate::appearance::Appearance>()
            .presets
            .iter()
            .find(|p| p.name == *provider)
            .map(presets::extra_args)
            .unwrap_or_default();
        Some(Start {
            env: Vec::new(),
            cwd: cwd.clone(),
            resume: conversation.clone(),
            new_id: None,
            mode: mode.clone(),
            model: model.clone(),
            effort: effort.clone(),
            extra_args,
            branch: None,
        })
    }

    /// The agent tab pane `pane` shows, if it shows one.
    pub(crate) fn pane_agent_tab(&self, pane: PaneId) -> Option<Entity<AgentTab>> {
        self.agents
            .get(&self.model.pane(pane)?.active)
            .map(|slot| slot.view.clone())
    }

    /// The agent tab the focused pane shows, if it shows one.
    /// "Answer Waiting Question" (⌘⇧A, the palette, a banner; batch 3, chore 8): the oldest
    /// question an agent tab waits on, its tab shown and the keys on its card. False when none
    /// waits.
    pub(crate) fn answer_waiting_question(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let asks: Vec<(TabId, Instant)> = self
            .agents
            .iter()
            .filter_map(|(tab, slot)| Some((*tab, slot.view.read(cx).waiting_ask_since()?)))
            .collect();
        let Some(tab) = crate::agent_ask::oldest(&asks) else {
            return false;
        };
        self.select_tab(tab, window, cx);
        self.close_menus();
        self.focus_active(window, cx);
        if let Some(slot) = self.agents.get(&tab) {
            slot.view.update(cx, |t, cx| t.land_on_ask(cx));
        }
        true
    }

    /// A click on agent tab `tab`'s banner (the opens fixed, 2026-11-23): its tab shown and the
    /// card it waits on with the keys (a question's, or a permission's, brought into sight).
    pub(crate) fn show_agent_waiting(
        &mut self,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_tab(tab, window, cx);
        self.close_menus();
        self.focus_active(window, cx);
        if let Some(slot) = self.agents.get(&tab) {
            slot.view.update(cx, |t, cx| t.land_on_waiting(cx));
        }
    }

    pub(crate) fn focused_agent_tab(&self) -> Option<(TabId, Entity<AgentTab>)> {
        let tab = self.model.focused_tab()?;
        Some((tab, self.agents.get(&tab)?.view.clone()))
    }

    /// A new agent tab of `provider` at the end of `pane`'s bar (its + menu, ⌘K), where the
    /// terminal the pane shows is now (else where the active terminal is, else its or the
    /// active one's project, else your home: `new_agent_folder`). Its view is made on the next
    /// frame (`ensure_agent_tabs`), and takes the keyboard there.
    pub(crate) fn new_agent_tab(
        &mut self,
        pane: PaneId,
        provider: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<TabId> {
        let _ = window;
        let session = self.pane_session(pane);
        let folder = new_agent_folder(
            session.and_then(|s| self.folder_now(s)),
            self.active_folder_now(),
            session
                .and_then(|s| s.project.clone())
                .or_else(|| self.active_project()),
        );
        let kind = self.new_agent_kind(provider, folder, None, None, cx);
        self.add_agent_tab(pane, kind, None, cx)
    }

    /// ⌘T after an agent tab (`new_tab_menu::plan_like`): an agent tab of `provider` at the end
    /// of `pane`'s bar, in `cwd` (that tab's folder), with its `model` and `effort`, in the
    /// provider's default mode.
    pub(crate) fn new_agent_like(
        &mut self,
        pane: PaneId,
        provider: &'static str,
        cwd: PathBuf,
        model: Option<String>,
        effort: Option<String>,
        cx: &mut Context<Self>,
    ) -> Option<TabId> {
        let kind = self.new_agent_kind(provider, Some(cwd), model, effort, cx);
        self.add_agent_tab(pane, kind, None, cx)
    }

    /// Fork (batch 3, chore 2): a new agent tab right after `source` in its pane, of the same
    /// agent, folder and settings, titled "⟨source⟩ (fork)", shown and focused, starting from
    /// `seed` (the chat before the message, the message in its box unsent). `source` is left as
    /// it is.
    fn open_fork(
        &mut self,
        source: TabId,
        seed: &crate::agent_tab::Seed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(seed) = seed.0.borrow_mut().take() else {
            return;
        };
        let Some(TabKind::Agent {
            provider,
            cwd,
            mode,
            model,
            effort,
            ..
        }) = self.model.tab(source).map(|t| t.kind.clone())
        else {
            return;
        };
        let Some((_, pane)) = self.model.locate(source) else {
            return;
        };
        let name = self.agent_title(source).to_string();
        let kind = TabKind::Agent {
            provider,
            cwd,
            conversation: None,
            mode,
            title: Some(crate::agent_tab::fork_title(&name)),
            model,
            effort,
        };
        let tip = crate::agent_tab::fork_tip(&name, &seed.text);
        let Some(tab) = self.add_agent_tab(pane, kind, Some(source), cx) else {
            return;
        };
        self.fork_origins.insert(tab, (source, tip));
        self.pending_forks.insert(tab, (seed, name));
        self.ensure_agent_tabs(window, cx);
    }

    /// `kind` (a new agent tab) in `pane`: after tab `after`, else at the end of its bar; its
    /// folder is the newest of Recent.
    fn add_agent_tab(
        &mut self,
        pane: PaneId,
        kind: TabKind,
        after: Option<TabId>,
        cx: &mut Context<Self>,
    ) -> Option<TabId> {
        let TabKind::Agent { cwd, .. } = &kind else {
            return None;
        };
        let cwd = cwd.clone();
        let opened = self.model.add_tab(pane, kind)?;
        let place = after.and_then(|after| {
            let tabs = &self.model.pane(pane)?.tabs;
            tabs.iter().position(|t| t.id == after)
        });
        if let Some(at) = place {
            self.model.move_tab(opened.tab, pane, at + 1);
        }
        self.note_recent_folder(cwd, cx);
        self.sync();
        self.save();
        cx.notify();
        Some(opened.tab)
    }

    /// The agent tab beside terminal `sN` (`terminal`), split to its right (a provider preset's
    /// launch, R6), in the terminal's folder.
    pub(crate) fn agent_beside(
        &mut self,
        terminal: u64,
        provider: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let _ = window;
        let Some((_, pane)) = self
            .model
            .terminal_tab(terminal)
            .and_then(|tab| self.model.locate(tab))
        else {
            return;
        };
        let session = self.sessions.items().iter().find(|s| s.id == terminal);
        let folder = new_agent_folder(
            session.and_then(|s| self.folder_now(s)),
            self.active_folder_now(),
            session.and_then(|s| s.project.clone()),
        );
        let kind = self.new_agent_kind(provider, folder, None, None, cx);
        let TabKind::Agent { cwd, .. } = &kind else {
            return;
        };
        let cwd = cwd.clone();
        if self.model.split(pane, Axis::Row, kind).is_none() {
            return;
        }
        self.note_recent_folder(cwd, cx);
        self.sync();
        self.save();
        cx.notify();
    }

    /// A fresh agent tab of `provider` in `folder` (none: your home), in its default mode, with
    /// `model` and `effort` (none: the agent's own; ⌘T carries an agent tab's, chore 2026-11-23).
    fn new_agent_kind(
        &self,
        provider: &'static str,
        folder: Option<PathBuf>,
        model: Option<String>,
        effort: Option<String>,
        cx: &App,
    ) -> TabKind {
        let cwd = folder
            .or_else(|| self.places.home.clone())
            .or_else(fuxx_base::paths::home)
            .unwrap_or_else(|| PathBuf::from("/"));
        // Over ACP when the Agents setting says so and the agent has an ACP twin (M11av), or always for an agent run
        // only that way (M11ax): the tab's provider id says it.
        let chosen = cx
            .try_global::<crate::appearance::Appearance>()
            .map_or_else(Default::default, |a| a.agent_protocol);
        let id = providers::protocol::new_tab_provider(provider, chosen);
        // Its default mode, unless this Mac remembers the agent refusing it (2026-11-24: agy's
        // account has no Auto): then the mode it ran in instead, with no warning.
        let default = providers::by_name(&id).and_then(|p| p.info().default_mode);
        let mode = crate::mode_memory::start_mode_in(cx, provider, default);
        TabKind::Agent {
            provider: id,
            cwd,
            conversation: None,
            mode,
            title: None,
            model,
            effort,
        }
    }

    /// Show sessions' Resume (M11az): a new agent tab of `agent` in `cwd`, on session `id`, in the focused pane; Settings
    /// closes.
    pub(crate) fn resume_session(
        &mut self,
        agent: &str,
        cwd: PathBuf,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Not one a confirmed delete is taking now, from any list or menu (the review's finding 3).
        if crate::agent_sessions::is_deleting(&id, cx) {
            return;
        }
        let (Some(provider), Some(pane)) = (providers::by_name(agent), self.model.focused_pane())
        else {
            return;
        };
        let kind = self.new_agent_kind(provider.info().name, Some(cwd), None, None, cx);
        self.add_agent_tab(pane, crate::agent_sessions::resume_kind(kind, id), None, cx);
        self.close_preferences(window, cx);
    }

    /// Every agent tab's session: its view's, else its saved one (M11az: never deleted while shown).
    pub(crate) fn agent_conversations(&self, cx: &App) -> Vec<String> {
        let tabs = self.agent_conversation_tabs(cx).into_iter();
        tabs.map(|(_, id)| id).collect()
    }

    /// `agent_conversations`, each with its tab.
    pub(crate) fn agent_conversation_tabs(&self, cx: &App) -> Vec<(TabId, String)> {
        let model = &self.model;
        let tabs = model
            .workspaces()
            .iter()
            .flat_map(|w| model.agent_tabs(w.id));
        tabs.filter_map(|tab| {
            let live = self
                .agents
                .get(&tab)
                .and_then(|s| s.view.read(cx).resume_id());
            let saved = match model.tab(tab).map(|t| &t.kind) {
                Some(TabKind::Agent { conversation, .. }) => conversation.as_ref(),
                _ => None,
            };
            crate::agent_sessions::session_of(live, saved).map(|id| (tab, id))
        })
        .collect()
    }

    /// Agent tab `tab`'s title: yours or its first message's, else its provider's label.
    pub(crate) fn agent_title(&self, tab: TabId) -> SharedString {
        match self.model.tab(tab).map(|t| &t.kind) {
            Some(TabKind::Agent {
                title: Some(title), ..
            }) => title.clone().into(),
            Some(TabKind::Agent { provider, .. }) => provider_look(provider).0,
            _ => SharedString::default(),
        }
    }

    /// Whether agent tab `tab` is in a turn or waits for you (closing it asks first). Read from
    /// the view: a decision, not something the chrome draws.
    pub(crate) fn agent_busy(&self, tab: TabId, cx: &App) -> bool {
        self.agents.get(&tab).is_some_and(|slot| {
            matches!(
                slot.view.read(cx).shown_status(),
                Status::Working | Status::Waiting
            )
        })
    }

    /// Close agent tab `tab` (its ×, ⌘W, its menu, a workspace closing). `ask`: while it works
    /// or waits for you, a native sheet asks first (Cancel keeps it). Closing ends its process
    /// (no respawn), then it goes like a browser tab: with nothing left, the window.
    pub(crate) fn close_agent_tab(
        &mut self,
        tab: TabId,
        ask: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ask && self.agent_busy(tab, cx) {
            let title = self.agent_title(tab);
            let label = self.agents[&tab].label.clone();
            let waiting = self.agents[&tab].view.read(cx).status() == Status::Waiting;
            let detail = if waiting {
                format!("{label} is waiting for you.")
            } else {
                format!("{label} is still working.")
            };
            let answer = window.prompt(
                PromptLevel::Warning,
                &format!("Close {title}?"),
                Some(&detail),
                &["Close", "Cancel"],
                cx,
            );
            cx.spawn_in(window, async move |this, cx| {
                if answer.await != Ok(0) {
                    return;
                }
                this.update_in(cx, |this, window, cx| {
                    this.close_agent_tab(tab, false, window, cx)
                })
                .ok();
            })
            .detach();
            return;
        }
        // Its forks' first rows name it no more as a link (batch 3, chore 2).
        let forks: Vec<TabId> = self
            .fork_origins
            .iter()
            .filter(|(_, (source, _))| *source == tab)
            .map(|(fork, _)| *fork)
            .collect();
        for fork in forks {
            if let Some(slot) = self.agents.get(&fork) {
                slot.view.update(cx, |view, cx| view.fork_source_closed(cx));
            }
        }
        if let Some(slot) = self.agents.get(&tab) {
            // Its open edits end as not ok, and it stops working.
            let id = slot.id;
            crate::edit_ledger_global::update(cx, |l, now| l.end_agent(id, now));
            if let Some(session) = slot.view.read(cx).resume_id() {
                crate::agent_sessions::on_closed(&session, cx);
            }
            let slot = &self.agents[&tab];
            slot.view.update(cx, |view, _| view.end());
        }
        if self.model.close_tab(tab).is_none() {
            return;
        }
        if let Some(menu) = &self.pane_tab_menu
            && menu.tab == tab
        {
            self.pane_tab_menu = None;
        }
        self.sync();
        self.save();
        // Its waits end now (`sync` noted it closed), their replies before a quit.
        let mut conns = self.check_waits(&[], cx);
        if self.all_gone() {
            conns.extend(self.subscribers.iter().cloned());
            self.quit_after_flush(conns, None, window, cx);
            return;
        }
        self.activate(window, cx);
    }

    /// What agent tab `tab` told the Workspace. Each change the chrome shows is saved into the
    /// model (or the slot) here, outside drawing, and notifies.
    fn on_agent_event(
        &mut self,
        tab: TabId,
        event: &AgentTabEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            AgentTabEvent::Title(title) => {
                if let Some(TabKind::Agent {
                    provider,
                    cwd,
                    conversation,
                    mode,
                    title: None,
                    model,
                    effort,
                }) = self.model.tab(tab).map(|t| t.kind.clone())
                {
                    let kind = TabKind::Agent {
                        provider,
                        cwd,
                        conversation,
                        mode,
                        title: Some(title.clone()),
                        model,
                        effort,
                    };
                    self.model.set_kind(tab, kind);
                    self.save();
                    cx.notify();
                }
            }
            AgentTabEvent::Conversation(id) => {
                if let Some(TabKind::Agent {
                    provider,
                    cwd,
                    mode,
                    title,
                    model,
                    effort,
                    ..
                }) = self.model.tab(tab).map(|t| t.kind.clone())
                {
                    // The mode its process runs in (chosen on the chip before the first
                    // message, call 6) is saved with the conversation it runs.
                    let running = self
                        .agents
                        .get(&tab)
                        .and_then(|slot| slot.view.read(cx).mode().map(str::to_string));
                    let kind = TabKind::Agent {
                        provider,
                        cwd,
                        conversation: Some(id.clone()),
                        mode: running.or(mode),
                        title,
                        model,
                        effort,
                    };
                    self.model.set_kind(tab, kind);
                    self.save();
                }
            }
            AgentTabEvent::Settings {
                model,
                effort,
                mode,
            } => {
                if let Some(TabKind::Agent {
                    provider,
                    cwd,
                    conversation,
                    title,
                    ..
                }) = self.model.tab(tab).map(|t| t.kind.clone())
                {
                    let kind = TabKind::Agent {
                        provider,
                        cwd,
                        conversation,
                        mode: mode.clone(),
                        title,
                        model: model.clone(),
                        effort: effort.clone(),
                    };
                    self.model.set_kind(tab, kind);
                    self.save();
                }
            }
            AgentTabEvent::Folder(folder) => {
                if let Some(TabKind::Agent {
                    provider,
                    conversation,
                    mode,
                    title,
                    model,
                    effort,
                    ..
                }) = self.model.tab(tab).map(|t| t.kind.clone())
                {
                    let kind = TabKind::Agent {
                        provider,
                        cwd: folder.clone(),
                        conversation,
                        mode,
                        title,
                        model,
                        effort,
                    };
                    self.model.set_kind(tab, kind);
                    self.note_recent_folder(folder.clone(), cx);
                    self.save();
                }
            }
            AgentTabEvent::NewConversationIn(folder) => {
                let provider = match self.model.tab(tab).map(|t| &t.kind) {
                    Some(TabKind::Agent { provider, .. }) => providers::by_name(provider),
                    _ => None,
                };
                if let (Some(provider), Some((_, pane))) = (provider, self.model.locate(tab)) {
                    let kind = self.new_agent_kind(
                        provider.info().name,
                        Some(folder.clone()),
                        None,
                        None,
                        cx,
                    );
                    self.add_agent_tab(pane, kind, Some(tab), cx);
                }
            }
            AgentTabEvent::OpenBranchSwitcher(folder) => {
                self.open_branch_switcher_in(folder.clone(), window, cx)
            }
            AgentTabEvent::Close => self.close_agent_tab(tab, false, window, cx),
            AgentTabEvent::LogIn(offered) => self.log_in_tab(tab, offered, window, cx),
            AgentTabEvent::OpenClassic(_) => self.open_classic(tab, window, cx),
            AgentTabEvent::Asleep(asleep) => {
                if let Some(slot) = self.agents.get_mut(&tab) {
                    slot.asleep = *asleep;
                }
                cx.notify();
            }
            AgentTabEvent::Flying => self.flying_toggle(tab, window, cx),
            // Flying fuxx's alone (`flying_after`).
            AgentTabEvent::TurnEnded => {}
            AgentTabEvent::ResumeAsked(text) => {
                self.check_holder_then_resume(tab, text.clone(), window, cx)
            }
            // Before a `Status` (which notifies); a new question while it already waits (a
            // second permission) has no `Status` after it, so it notifies itself.
            AgentTabEvent::Question { question, live } => {
                let mut asked = None;
                let looking = self.model.focused_tab() == Some(tab) && self.window_active;
                if let Some(slot) = self.agents.get_mut(&tab) {
                    let new = question.is_some() && slot.question != *question;
                    slot.question = question.clone();
                    if slot.status == Status::Waiting {
                        cx.notify();
                    } else if slot.view.read(cx).questions_by_message()
                        && notifier::tells_asked(new, *live, looking)
                    {
                        // A question the agent didn't wait on (agy, 2026-11-24): no Waiting
                        // follows, so it notifies itself, under its own title ("agy asked a
                        // question"; the body "agy asked: …").
                        let title = notifier::asked_title(slot.view.read(cx).who());
                        asked = question.clone().map(|q| (q, slot.label.to_string(), title));
                    }
                }
                if let Some((question, agent, title)) = asked {
                    let ws = self.model.locate(tab).map(|(ws, _)| ws);
                    self.notify_agent(
                        tab,
                        ws,
                        &agent,
                        Status::Waiting,
                        Some(&question),
                        None,
                        None,
                        Some(&title),
                        cx,
                    );
                    cx.notify();
                }
            }
            AgentTabEvent::Status { status, live } => {
                self.set_agent_status(tab, *status, *live, cx)
            }
            // Spec §1.5: an error or a non-zero exit is an Activity note too.
            AgentTabEvent::Failed(why) => {
                if let Some(slot) = self.agents.get_mut(&tab) {
                    slot.activity.happened(why, fuxx_base::clock::now());
                    cx.notify();
                }
            }
            AgentTabEvent::BlockDropped(drag) => self.attach_block(tab, drag, cx),
            AgentTabEvent::Fork(seed) => self.open_fork(tab, seed, window, cx),
            // Batch 3, wave 3: the chat's and the box's menus, its links, its pills' files.
            AgentTabEvent::ContextMenu {
                at,
                selection,
                link,
            } => self.open_chat_menu(tab, *at, selection.clone(), link.clone(), window, cx),
            AgentTabEvent::BoxMenu { at, has_sel } => {
                self.open_box_menu(tab, *at, *has_sel, window, cx)
            }
            AgentTabEvent::OpenLink(url) => self.open_link(tab, url, window, cx),
            AgentTabEvent::OpenFile(path) => self.open_file_tab(
                path.clone(),
                crate::layout_model::FileMode::Plain,
                window,
                cx,
            ),
            AgentTabEvent::OpenPlan(path) => {
                self.open_file_tab(
                    path.clone(),
                    crate::layout_model::FileMode::Plain,
                    window,
                    cx,
                );
                self.open_in_preview(path, None, cx);
            }
            AgentTabEvent::ShellEnded { words, failed } => {
                self.shell_ended(tab, words, *failed, cx)
            }
            AgentTabEvent::OpenDiff(path) => self.open_file_tab(
                path.clone(),
                crate::layout_model::FileMode::Diff,
                window,
                cx,
            ),
            AgentTabEvent::RevealInFiles(path) => self.reveal_in_files(path, window, cx),
            AgentTabEvent::OpenChanges => {
                self.open_right_panel(crate::right_sidebar::Panel::Changes, window, cx)
            }
            AgentTabEvent::ShowForkSource => {
                if let Some(&(source, _)) = self.fork_origins.get(&tab)
                    && self.agents.contains_key(&source)
                {
                    self.select_tab(source, window, cx);
                }
            }
            AgentTabEvent::Edit { call, paths } => {
                if let Some((id, mark)) = self.agent_ledger_who(tab) {
                    let (call, paths) = (format!("a{id}:{call}"), paths.clone());
                    crate::edit_ledger_global::update(cx, |l, now| {
                        l.edit_started(&call, mark, paths, now)
                    });
                }
            }
            AgentTabEvent::EditNoted { paths, note } => {
                self.store_notes(tab, paths.clone(), note.clone(), cx)
            }
            AgentTabEvent::EditDone { call, ok } => {
                if let Some((id, _)) = self.agent_ledger_who(tab) {
                    let call = format!("a{id}:{call}");
                    let ok = *ok;
                    crate::edit_ledger_global::update(cx, |l, now| l.edit_finished(&call, ok, now));
                }
            }
        }
        self.flying_after(tab, event, cx);
    }

    /// Files the agent's reason for an edit that finished OK (M11ag): each path is read off the
    /// UI thread (not over `REFUSE_ABOVE`), each new text's anchor becomes a `Note` stamped with
    /// the agent and the clock as it is now (made once, so nothing ticks). A path with no text
    /// to find (an agent that gives none) or only removed text gets a `Light` reason to wait
    /// for the file tab that sees the change (`edit_notes::light_kind`); a text that is not
    /// found, and a call the provider gives no note, give nothing.
    ///
    /// Texts with nothing to look for in the file (`edit_notes::needs_read`) are settled here,
    /// in the turn the agent tab reported the finish in: the light is in the store before any
    /// file tab can read the change, so none misses it.
    pub(crate) fn store_notes(
        &mut self,
        tab: TabId,
        paths: Vec<PathBuf>,
        note: EditNote,
        cx: &mut Context<Self>,
    ) {
        let Some((slot, agent)) = self.agent_ledger_who(tab) else {
            return;
        };
        let now = fuxx_base::clock::now();
        let ms = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let clock: Arc<str> =
            clock_hm((ms / 1000) as i64, fuxx_base::clock::utc_offset(ms as u64)).into();
        let reason_key: Arc<str> = format!("a{slot}:{}", note.reason_id).into();
        let EditNote { reason, texts, .. } = note;
        let light = {
            let (agent, clock) = (agent.clone(), clock.clone());
            let (reason, reason_key) = (reason.clone(), reason_key.clone());
            move |kind: LightKind| Light {
                kind,
                agent: agent.clone(),
                clock: clock.clone(),
                reason: reason.clone(),
                reason_key: reason_key.clone(),
                at: Instant::now(),
            }
        };
        if !edit_notes::needs_read(&texts) {
            if let Some(kind) = edit_notes::light_kind(&texts, false) {
                edit_notes::update(cx, |store| {
                    for path in paths {
                        store.expect_light(path, light(kind));
                    }
                });
            }
            return;
        }
        let found = cx.background_spawn(async move {
            paths
                .into_iter()
                .map(|path| {
                    let anchors = read_for_notes(&path).map_or_else(Vec::new, |text| {
                        texts.iter().filter_map(|t| anchor_in(&text, t)).collect()
                    });
                    let light = edit_notes::light_kind(&texts, !anchors.is_empty());
                    (path, anchors, light)
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |_, cx| {
            let found = found.await;
            cx.update(|cx| {
                edit_notes::update(cx, |store| {
                    for (path, anchors, kind) in found {
                        let mut seen: Vec<(Vec<String>, usize)> = Vec::new();
                        for (anchor, hint) in anchors {
                            if seen.contains(&(anchor.clone(), hint)) {
                                continue;
                            }
                            seen.push((anchor.clone(), hint));
                            store.add(
                                path.clone(),
                                Note {
                                    id: 0,
                                    agent: agent.clone(),
                                    clock: clock.clone(),
                                    reason: reason.clone(),
                                    reason_key: reason_key.clone(),
                                    anchor: Arc::new(anchor),
                                    hint,
                                },
                            );
                        }
                        if let Some(kind) = kind {
                            store.expect_light(path, light(kind));
                        }
                    }
                });
            });
        })
        .detach();
    }

    /// Tells the edit ledger of agent slots that left without `close_agent_tab` (`sync` noted
    /// them): nothing of theirs stays open.
    pub(crate) fn end_gone_agents(&mut self, cx: &mut Context<Self>) {
        if self.agents_ended.is_empty() {
            return;
        }
        let ids = std::mem::take(&mut self.agents_ended);
        crate::edit_ledger_global::update(cx, |l, now| {
            ids.iter().for_each(|id| l.end_agent(*id, now))
        });
    }

    /// Agent tab `tab`'s slot id and the mark the edit ledger knows its agent by.
    fn agent_ledger_who(&self, tab: TabId) -> Option<(u64, AgentMark)> {
        let slot = self.agents.get(&tab)?;
        let Some(TabKind::Agent { provider, .. }) = self.model.tab(tab).map(|t| &t.kind) else {
            return None;
        };
        Some((slot.id, agent_mark_for(provider)))
    }

    /// Reports to the edit ledger that agent tab `tab` is (or no longer is) working. Its key is
    /// its slot id with the top bit set, so it can't meet a terminal's session id.
    fn ledger_agent_working(&self, tab: TabId, on: bool, cx: &mut Context<Self>) {
        let (Some((id, mark)), Some((ws, _))) =
            (self.agent_ledger_who(tab), self.model.locate(tab))
        else {
            return;
        };
        crate::edit_ledger_global::update(cx, |l, now| {
            l.working(ws, mark, edit_ledger::agent_key(id), on, now)
        });
    }

    /// Command block `drag` dropped on agent tab `tab` (its body or its tab in a bar, spec
    /// §1.7): the block's output is read off the UI thread (the Term lock held only for the
    /// read, as Copy output does), made into "command + exit code + output" text
    /// (`block_view::attachment_text`, with the block's outcome when dropped), and attached to the tab's next message, shown as a chip
    /// under its composer. It only waits there: nothing is sent, and a paused tab stays paused
    /// (R13: only your send resumes it, through the holder check). Nothing when the block has
    /// left the grid by then, or the tab is gone.
    pub(crate) fn attach_block(&mut self, tab: TabId, drag: &BlockDrag, cx: &mut Context<Self>) {
        let Some(view) = self.agents.get(&tab).map(|slot| slot.view.downgrade()) else {
            return;
        };
        let BlockDrag {
            id, command, core, ..
        } = drag.clone();
        // Its outcome as it is now (a block that finished during the drag has its exit code);
        // the command is the one the chip showed.
        let text = cx.background_spawn(async move {
            let (output, outcome) = core.block_output_and_outcome(&id)?;
            Some(block_view::attachment_text(
                command.as_deref(),
                outcome,
                &output,
            ))
        });
        cx.spawn(async move |_, cx| {
            if let Some(text) = text.await {
                let _ = view.update(cx, |t, cx| {
                    t.attach(crate::agent_tab::Attachment::Text(text), cx)
                });
            }
        })
        .detach();
    }

    /// For agent tab `tab` what `set_status` does for a terminal: its status and since when;
    /// Done pops once, as it arrives, if its row is on screen; an Activity entry; and a
    /// notification by the M4 rules (not while you look at it): a 🔔 list entry (about no
    /// terminal) and, unless a short run, the sound and a banner (naming the tab, so its click
    /// goes there: `About::Tab`; its subtitle names the provider, its body says the question or
    /// what the tab was doing, its title). `live: false` (history replayed, the pause before
    /// "Open in classic view") is not news: no pop, no Activity entry, no notification.
    pub(crate) fn set_agent_status(
        &mut self,
        tab: TabId,
        new: Status,
        live: bool,
        cx: &mut Context<Self>,
    ) {
        let looking = self.model.focused_tab() == Some(tab);
        let window_active = self.window_active;
        let ws = self.model.locate(tab).map(|(ws, _)| ws);
        let pops = live && !self.restoring && ws.is_some_and(|ws| self.workspace_row_on_screen(ws));
        let doing = match self.model.tab(tab).map(|t| &t.kind) {
            Some(TabKind::Agent { title, .. }) => title.clone(),
            _ => None,
        };
        let Some(old) = self.agents.get(&tab).map(|slot| slot.status) else {
            return;
        };
        if live {
            self.note_finish(tab, old, new, looking && window_active);
        }
        if old != new && (live || new != Status::Working) {
            let (was, is) = (old == Status::Working, new == Status::Working);
            if was != is {
                self.ledger_agent_working(tab, is, cx);
            }
        }
        let Some(slot) = self.agents.get_mut(&tab) else {
            return;
        };
        // How long it worked, when a Working stretch ends here (for a Done notification).
        let worked = (old == Status::Working && new != old).then(|| slot.since.elapsed());
        // The log's `lasted` is read before `since` is reset.
        let lasted = slot.since.elapsed();
        slot.status = new;
        if old != new {
            slot.since = Instant::now();
        }
        if new != Status::Done {
            slot.pop = None;
        } else if old != Status::Done && pops {
            self.pops += 1;
            slot.pop = Some((self.pops, Instant::now()));
        }
        let question = slot.question.clone().filter(|_| new == Status::Waiting);
        if live && old != new {
            slot.activity
                .status(new, lasted, question.clone(), fuxx_base::clock::now());
        }
        let agent = slot.label.to_string();
        // As `set_status` for a terminal: every change is a `status.changed` event (M11aa
        // Task 10); a notification only when it is news.
        if old != new {
            self.emit_agent(&Event::StatusChanged { from: old, to: new }, tab);
        }
        if live && fuxx_term::status::should_notify(old, new, looking, window_active) {
            self.notify_agent(
                tab,
                ws,
                &agent,
                new,
                question.as_deref(),
                worked,
                doing.as_deref(),
                None,
                cx,
            );
        }
        self.check_waits(&[], cx);
        cx.notify();
    }

    /// Agent tab `tab`'s notification (`set_agent_status`): as a terminal's, in workspace `ws`,
    /// by `agent` (its provider's label), and a `notification` event about the tab. `title`:
    /// what follows "—" in place of the status's own words (a question agy didn't wait on).
    #[allow(clippy::too_many_arguments)]
    fn notify_agent(
        &mut self,
        tab: TabId,
        ws: Option<WorkspaceId>,
        agent: &str,
        new: Status,
        question: Option<&str>,
        worked: Option<std::time::Duration>,
        doing: Option<&str>,
        title: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let Some((message, body)) = title
            .or(fuxx_term::status::message(new))
            .zip(notifier::body(new, question, worked, doing))
        else {
            return;
        };
        // A short run (an agent's pause) is in the 🔔 list but makes no banner.
        let banner = notifier::worth_a_banner(new, worked);
        self.tell_agent(tab, ws, agent, message, body, (new, false, banner), cx);
    }

    /// Agent tab `tab`'s background shell ended (chore 16): unless you are looking at the tab,
    /// told as a finished command is, "Background shell done" over `words`.
    fn shell_ended(&mut self, tab: TabId, words: &str, failed: bool, cx: &mut Context<Self>) {
        let looking = self.model.focused_tab() == Some(tab) && self.window_active;
        if looking {
            return;
        }
        let ws = self.model.locate(tab).map(|(ws, _)| ws);
        let agent = self
            .agents
            .get(&tab)
            .map(|slot| slot.label.to_string())
            .unwrap_or_default();
        let message = if failed {
            "Background shell failed"
        } else {
            "Background shell done"
        };
        let body = words.to_string();
        self.tell_agent(
            tab,
            ws,
            &agent,
            message,
            body,
            (Status::Done, failed, true),
            cx,
        );
    }

    /// Agent tab `tab`'s news in workspace `ws`, by `agent`: `message` after "—" in the
    /// banner's title and `body` under it; the `notification` event about the tab, its 🔔
    /// entry (`status`, `failed`) and, with `banner`, the banner (a click goes to the tab).
    #[allow(clippy::too_many_arguments)]
    fn tell_agent(
        &mut self,
        tab: TabId,
        ws: Option<WorkspaceId>,
        agent: &str,
        message: &str,
        body: String,
        (status, failed, banner): (Status, bool, bool),
        cx: &mut Context<Self>,
    ) {
        let name = ws.map_or_else(
            || agent.to_string(),
            |ws| self.workspace_label(ws).to_string(),
        );
        let group = ws.and_then(|ws| self.group_label(ws));
        let number = ws.and_then(|ws| self.workspace_number(ws)).unwrap_or(0);
        let summary = notifier::banner_title(&name, message);
        let subtitle = notifier::banner_subtitle(number, group.as_deref(), &name, Some(agent));
        let posted = Event::Notification {
            title: &summary,
            body: &body,
        };
        self.emit_agent(&posted, tab);
        self.note_notification(notification_list::Entry {
            terminal: None,
            title: name,
            message: body.clone(),
            status: Some(status),
            failed,
            at: Instant::now(),
        });
        if !banner {
            return;
        }
        // It names its tab, so a click goes there (the opens fixed, 2026-11-23).
        let about = Some(fuxx_ui::platform::native_notify::About::Tab {
            run: fuxx_ui::platform::native_notify::this_run(),
            id: tab.0,
        });
        self.post_banner(summary, subtitle, body, about, cx);
    }

    /// The agent tabs of the shown panes, in layout then bar order: each tab, its `aN` and its
    /// status (their marks, R2).
    /// The agent tabs on screen: each shown pane's active tab that is one.
    pub(crate) fn agents_on_screen(&self) -> std::collections::HashSet<TabId> {
        let Some(tree) = self.shown_layout() else {
            return Default::default();
        };
        tree.leaves()
            .into_iter()
            .filter_map(|pane| self.model.pane(pane))
            .map(|p| p.active)
            .filter(|tab| self.agents.contains_key(tab))
            .collect()
    }

    /// After a frame: an agent tab on screen now that wasn't last frame was just shown (first
    /// shown, back from another tab or workspace, in a new split) — its box's sweep runs once.
    /// A redraw, a focus change between panes on screen, typing or the window's focus shows
    /// nothing new, so starts nothing.
    pub(crate) fn note_agents_shown(&mut self, cx: &mut Context<Self>) {
        let now = self.agents_on_screen();
        for tab in now.difference(&self.agents_shown) {
            if let Some(slot) = self.agents.get(tab) {
                slot.view.update(cx, |t, cx| t.shown(cx));
            }
        }
        self.agents_shown = now;
    }

    pub(crate) fn tab_agents(&self) -> Vec<(TabId, u64, Status)> {
        let Some(tree) = self.shown_layout() else {
            return Vec::new();
        };
        tree.leaves()
            .into_iter()
            .filter_map(|pane| self.model.pane(pane))
            .flat_map(|p| &p.tabs)
            .filter_map(|t| {
                let slot = self.agents.get(&t.id)?;
                Some((t.id, slot.id, slot.status))
            })
            .collect()
    }

    /// A message from paused agent tab `tab` (R13): one fresh `ps` (on the background
    /// executor, capped at 2 s) says whether another process holds its conversation
    /// (`conversation_holder`), then the tab sends (resuming) or warns and keeps `text`. While
    /// its classic view is opening, it is held without a look; while a check runs, another
    /// send (Enter again) is ignored.
    fn check_holder_then_resume(
        &mut self,
        tab: TabId,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.agents.get(&tab).map(|slot| slot.view.clone()) else {
            return;
        };
        let found = match self.model.tab(tab).map(|t| t.kind.clone()) {
            Some(TabKind::Agent {
                provider,
                conversation,
                ..
            }) => providers::by_name(&provider).map(|p| (p, conversation)),
            _ => None,
        };
        // Its agent gone (an added one removed in Settings): it says so and keeps your text —
        // never a silent nothing (the chore after M11ba).
        let Some((provider, conversation)) = found else {
            view.update(cx, |view, cx| {
                view.resume_after_classic(text, Holder::Unchecked, None, cx)
            });
            return;
        };
        if self.classic_opening.contains(&tab) {
            view.update(cx, |view, cx| {
                view.resume_after_classic(text, Holder::Held, Some(OPENING.into()), cx)
            });
            return;
        }
        if !self.resume_checks.insert(tab) {
            return; // its first send's check still runs
        }
        let id = conversation.or_else(|| view.read(cx).resume_id());
        // Another fuxx tab on it, in this window or another (M11ba): no two on one session.
        let this_window = window.window_handle().window_id();
        let here = self.agent_conversation_tabs(cx);
        let held =
            |id: &str| crate::agent_tab::idle::fuxx_tab_holds(&here, tab, id, this_window, cx);
        if id.as_deref().is_some_and(held) {
            self.resume_checks.remove(&tab);
            view.update(cx, |view, cx| {
                view.resume_after_classic(text, Holder::FuxxTab, None, cx)
            });
            return;
        }
        // The classic view as the check counts on it, and its terminal's name.
        let (classic, terminal) = self.classic_seen(tab, cx);
        let terminal = terminal.map(|sid| self.terminal_label(sid));
        let own = view.read(cx).own_pids();
        let before = self.classic_of.get(&tab).copied();
        self.with_ps(window, cx, move |this, table, _, cx| {
            this.resume_checks.remove(&tab);
            // Its classic view started opening (or opened) meanwhile: this look is stale.
            if classic_changed(
                this.classic_opening.contains(&tab),
                before,
                this.classic_of.get(&tab).copied(),
            ) {
                view.update(cx, |view, cx| {
                    view.resume_after_classic(text, Holder::Held, Some(OPENING.into()), cx)
                });
                return;
            }
            let holder = match &id {
                Some(id) => conversation_holder(table.as_deref(), provider, id, &own, &classic),
                None => Holder::Free, // nothing to resume: nothing to hold
            };
            view.update(cx, |view, cx| {
                view.resume_after_classic(text, holder, terminal, cx)
            });
        });
    }

    /// "Open in classic view" (R13): while it works or waits for you, a native sheet asks first.
    /// Then the tab's own process stops (it reads Done, no banner) and a terminal tab of the
    /// same pane runs the agent's own UI on the conversation (the provider's resume command,
    /// `classic_argv`).
    pub(crate) fn open_classic(&mut self, tab: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(TabKind::Agent {
            conversation: Some(_),
            ..
        }) = self.model.tab(tab).map(|t| &t.kind)
        else {
            return;
        };
        // Its classic view is opening: never a second one. A send's check runs: it may
        // resume the tab, so no classic view opens beside it (the tab says so).
        if self.classic_opening.contains(&tab) || self.still_checking(tab, cx) {
            return;
        }
        // Its classic view is open already: that terminal is shown, never a second one.
        if let Some(index) = self
            .classic_seen(tab, cx)
            .1
            .and_then(|sid| self.index_of(sid))
        {
            self.select(index, window, cx);
            return;
        }
        if !self.agent_busy(tab, cx) {
            self.open_classic_now(tab, window, cx);
            return;
        }
        let title = self.agent_title(tab);
        let label = self.agents[&tab].label.clone();
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Open {title} in classic view?"),
            Some(&format!("{label}'s turn stops.")),
            &["Open", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                this.open_classic_now(tab, window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// `open_classic` once asked (or not busy): the tab pauses, then one fresh `ps` checks that
    /// nothing else holds the conversation (a classic view left from before a restart, the
    /// provider's resume command typed elsewhere): held (or unchecked), the tab says so and no
    /// second one opens. Free, the classic view opens once the tab's own process is reaped. From the
    /// pause until then, the tab's classic view is opening (`classic_opening`).
    fn open_classic_now(&mut self, tab: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(TabKind::Agent {
            provider,
            conversation: Some(id),
            ..
        }) = self.model.tab(tab).map(|t| t.kind.clone())
        else {
            return;
        };
        let Some(provider) = providers::by_name(&provider) else {
            return;
        };
        // Only an id of the provider's shape is typed into a shell: else the tab says so and
        // stays as it is.
        if classic_command(provider, &id).is_none() {
            if let Some(slot) = self.agents.get(&tab) {
                let notice = bad_id_notice(provider.info().label);
                slot.view.update(cx, |view, cx| view.notice(notice, cx));
            }
            return;
        }
        if self.still_checking(tab, cx) || !self.classic_opening.insert(tab) {
            return; // a send's check runs, or opening already (a sheet answered twice)
        }
        // A classic view that may still run it (from before a restart, in a terminal this run
        // can't see): counted on, so no second one opens beside it.
        let (classic, _) = self.classic_seen(tab, cx);
        let view = self.agents.get(&tab).map(|slot| slot.view.clone());
        if let Some(view) = &view {
            view.update(cx, |view, cx| view.pause_for_classic(cx));
        }
        let own = view
            .as_ref()
            .map(|v| v.read(cx).own_pids())
            .unwrap_or_default();
        self.with_ps(window, cx, move |this, table, window, cx| {
            let holder = conversation_holder(table.as_deref(), provider, &id, &own, &classic);
            if holder != Holder::Free {
                this.classic_opening.remove(&tab);
                if let Some(view) = &view {
                    view.update(cx, |view, cx| view.held(&holder, None, cx));
                }
                return;
            }
            this.open_classic_view(tab, view, window, cx);
        });
    }

    /// The classic view's terminal tab in agent tab `tab`'s pane, running the agent's own UI on
    /// its conversation, once the tab's own process (`view`'s) is reaped (bounded: its SIGKILL
    /// comes after `TERM_GRACE`), never beside it: one still running past `REAP_WAIT` more,
    /// none opens and the tab says so. Either way the tab's classic view is no longer opening.
    fn open_classic_view(
        &mut self,
        tab: TabId,
        view: Option<Entity<AgentTab>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(TabKind::Agent {
            provider,
            cwd,
            conversation: Some(id),
            ..
        }) = self.model.tab(tab).map(|t| t.kind.clone())
        else {
            self.classic_opening.remove(&tab);
            return;
        };
        let (Some(p), Some((_, pane))) = (providers::by_name(&provider), self.model.locate(tab))
        else {
            self.classic_opening.remove(&tab);
            return;
        };
        // Checked before the pause (`open_classic_now`); again here, where it is typed.
        let Some(command) = classic_command(p, &id) else {
            self.classic_opening.remove(&tab);
            if let Some(view) = &view {
                let notice = bad_id_notice(p.info().label);
                view.update(cx, |view, cx| view.notice(notice, cx));
            }
            return;
        };
        // On the tab's account (M11aw): its env in front.
        let env = view.as_ref().map(|v| v.read(cx).account_env().to_vec());
        let command = crate::accounts::with_env(&env.unwrap_or_default(), &command);
        let project = (self.places.home.as_ref() != Some(&cwd)).then_some(cwd);
        let launch = Launch {
            saved: SavedSession {
                project,
                preset: Some(Preset {
                    name: provider.clone(),
                    command,
                }),
                ..Default::default()
            },
            run_preset: true,
        };
        let conversation = id.clone();
        let then: Opened = Box::new(move |this, opened, _, _| {
            this.classic_opening.remove(&tab);
            if let Some(id) = opened {
                this.classic_of.insert(tab, (id, Instant::now()));
                // The Agents panel counts it as open, the tab closed or not (2026-12-21).
                this.session_classics.insert(conversation, id);
                // A background-service terminal outlives fuxx: noted with the tab, so a
                // restart still counts on it (a local one ends with fuxx: not noted).
                let session = this.daemon_backed().then_some(id);
                if this.model.set_agent_classic(tab, session) {
                    this.save();
                }
            }
        });
        let reaped = |view: &Option<Entity<AgentTab>>, cx: &App| {
            view.as_ref().is_none_or(|v| v.read(cx).all_reaped())
        };
        if reaped(&view, cx) {
            self.open_session_then(launch, At::Tab(pane), Some(then), window, cx);
            return;
        }
        let until = Instant::now() + fuxx_agent::agent_process::TERM_GRACE + REAP_WAIT;
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(50))
                    .await;
                let Ok(reaped) = this.update(cx, |_, cx| reaped(&view, cx)) else {
                    return; // the workspace has gone
                };
                match reap_wait(reaped, Instant::now() >= until) {
                    ReapWait::Wait => continue,
                    ReapWait::Open => break,
                    ReapWait::Refuse => {
                        this.update(cx, |this, cx| {
                            this.classic_opening.remove(&tab);
                            if let Some(view) = &view {
                                view.update(cx, |view, cx| view.classic_not_opened(cx));
                            }
                        })
                        .ok();
                        return;
                    }
                }
            }
            this.update_in(cx, |this, window, cx| {
                this.open_session_then(launch, At::Tab(pane), Some(then), window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// Agent tab `tab`'s classic view as a holder check counts on it, and the terminal of this
    /// run that shows it (`classic_state` over its `classic_of` note, the session saved with
    /// the tab, and this run's terminals).
    pub(crate) fn classic_seen(&self, tab: TabId, cx: &App) -> (Classic, Option<u64>) {
        let entry = self
            .classic_of
            .get(&tab)
            .map(|&(sid, opened)| (sid, opened.elapsed() < CLASSIC_START));
        let seen = |id: u64| {
            let s = self.sessions.items().iter().find(|s| s.id == id)?;
            let view = s.view.read(cx);
            Some(SeenTerminal {
                service: view.daemon_id(),
                shell: (s.ssh.is_none() && !s.lost)
                    .then(|| view.working_folder().1)
                    .flatten(),
            })
        };
        classic_state(
            entry,
            self.model.agent_classic(tab),
            seen,
            fuxx_agent::agent_process::started_pids(),
        )
    }

    /// Whether a send's holder check runs for agent tab `tab`; if so, the tab says to try again
    /// (an "Open in classic view" it ignores).
    fn still_checking(&self, tab: TabId, cx: &mut App) -> bool {
        if !self.resume_checks.contains(&tab) {
            return false;
        }
        if let Some(slot) = self.agents.get(&tab) {
            slot.view
                .update(cx, |view, cx| view.notice(CHECKING_NOTICE.into(), cx));
        }
        true
    }

    /// This Mac's process table, read once on the background executor (`ps`, capped at 2 s;
    /// `None`: it failed), then `then` (the scenes give their own table: `shot_ps`).
    pub(crate) fn with_ps(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Option<Vec<Proc>>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        #[cfg(feature = "ui-shots")]
        let shot = self.shot_ps.clone();
        #[cfg(not(feature = "ui-shots"))]
        let shot: Option<Option<Vec<Proc>>> = None;
        cx.spawn_in(window, async move |this, cx| {
            let table = match shot {
                Some(table) => table,
                None => {
                    cx.background_executor()
                        .spawn(async { procs::ps_table() })
                        .await
                }
            };
            this.update_in(cx, |this, window, cx| then(this, table, window, cx))
                .ok();
        })
        .detach();
    }

    /// Session `sN` (`session`, a background-service one when `service`) is closing: an agent
    /// tab whose classic view it was forgets it (R13), so a later check no longer counts on it
    /// (a reused id after the service restarts would hold the tab for nothing). Only the
    /// service's own session clears a saved one (a local terminal may share its number).
    pub(crate) fn classic_terminal_closed(&mut self, session: u64, service: bool) {
        self.classic_of.retain(|_, &mut (sid, _)| sid != session);
        if service && self.model.forget_agent_classics_in(session) {
            self.save();
        }
    }

    /// The provider of agent tab `tab`, when fuxx knows it.
    pub(crate) fn agent_provider(&self, tab: TabId) -> Option<&'static str> {
        match &self.model.tab(tab)?.kind {
            TabKind::Agent { provider, .. } => providers::by_name(provider).map(|p| p.info().name),
            _ => None,
        }
    }

    /// Workspace `ws`'s agent tabs in reading order, each with whether Ask can fill it: its slot
    /// says so, and a tab with no slot yet (its view is made on the next frame) can if its
    /// provider is one fuxx has.
    fn ask_tabs(&self, ws: WorkspaceId) -> Vec<(TabId, bool)> {
        self.model
            .agent_tabs(ws)
            .into_iter()
            .map(|tab| {
                let ok = match self.agents.get(&tab) {
                    Some(slot) => slot.attachable,
                    None => self.agent_provider(tab).is_some(),
                };
                (tab, ok)
            })
            .collect()
    }

    /// The agent tab Ask goes to in workspace `ws`, if there is one.
    fn ask_pick(&self, ws: WorkspaceId) -> Option<TabId> {
        pick_agent_tab(&self.ask_tabs(ws), self.last_agent.get(&ws).copied())
    }

    /// What a file tab of workspace `ws` offers: Ask the agent it would go to (the picked tab's,
    /// else the last used anywhere, else Claude), or copy only on another host (spec §1.6).
    pub(crate) fn ask_target(&self, ws: WorkspaceId, _cx: &App) -> AskTo {
        if self.workspace_is_ssh(ws) {
            return AskTo::CopyOnly;
        }
        let picked = self.ask_pick(ws).and_then(|tab| self.agent_provider(tab));
        AskTo::Agent(ask_agent(picked, self.last_agent_provider))
    }

    /// Remember the focused tab if it is an agent tab: the one Ask goes to next in its
    /// workspace, and its provider the one the bar names where there is no agent tab.
    pub(crate) fn note_last_agent(&mut self) {
        let Some(tab) = self.model.focused_tab() else {
            return;
        };
        let (Some(provider), Some((ws, _))) = (self.agent_provider(tab), self.model.locate(tab))
        else {
            return;
        };
        self.last_agent.insert(ws, tab);
        self.last_agent_provider = Some(provider);
    }

    /// Tell every file tab which agent its bar's Ask names (`set_ask` draws it only on a change).
    pub(crate) fn tell_ask_targets(&mut self, cx: &mut Context<Self>) {
        let files: Vec<_> = self
            .file_views()
            .into_iter()
            .filter_map(|(tab, view)| Some((self.model.locate(tab)?.0, view)))
            .collect();
        for (ws, view) in files {
            let to = self.ask_target(ws, cx);
            view.update(cx, |view, cx| view.set_ask(to, cx));
        }
    }

    /// Ask the agent about `code` from file tab `file_tab` (M11ag): a code chip in the box of
    /// the agent tab Ask picks (a new one in the file tab's pane when the workspace has none),
    /// that tab shown with the keyboard in its box. Never sends. Nothing on another host.
    pub(crate) fn ask_code(
        &mut self,
        file_tab: TabId,
        code: CodeRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.attach_to_agent(file_tab, Attachment::Code(code), window, cx);
    }

    /// `chip` in the box of the agent tab Ask picks for tab `from`'s workspace (a new one in
    /// `from`'s pane when the workspace has none; `from` itself when it is an agent tab), that
    /// tab shown with the keyboard in its box (M11ag's Ask; batch 3's Add to Chat). Never
    /// sends. Nothing on another host.
    pub(crate) fn attach_to_agent(
        &mut self,
        from: TabId,
        chip: Attachment,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((ws, pane)) = self.model.locate(from) else {
            return;
        };
        if self.workspace_is_ssh(ws) {
            return;
        }
        let own = self.agents.contains_key(&from).then_some(from);
        let tab = match own.or_else(|| self.ask_pick(ws)) {
            Some(tab) => tab,
            None => {
                let provider = ask_agent(None, self.last_agent_provider);
                let Some(tab) = self.new_agent_tab(pane, provider, window, cx) else {
                    return;
                };
                tab
            }
        };
        match self.agents.get(&tab) {
            Some(slot) => {
                let view = slot.view.clone();
                view.update(cx, |view, cx| view.attach(chip, cx));
            }
            None => {
                let waiting = self.pending_chips.entry(tab).or_default();
                if attachable(waiting, &chip) {
                    waiting.push(chip);
                }
            }
        }
        self.last_agent.insert(ws, tab);
        if let Some(provider) = self.agent_provider(tab) {
            self.last_agent_provider = Some(provider);
        }
        // Shown and focused as a click on its tab does (its box takes the keyboard).
        self.model.select_tab(tab);
        self.sync();
        self.activate(window, cx);
    }

    /// Paths dropped on agent tab `tab`'s pill in a bar (batch 3, chore 5): the tab is shown,
    /// and they go into its box as pills (at the end: the box hasn't the keyboard yet).
    pub(crate) fn drop_on_agent_tab(
        &mut self,
        tab: TabId,
        drop: crate::agent_tab::pills::DropPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_tab(tab, window, cx);
        if let Some(slot) = self.agents.get(&tab) {
            let view = slot.view.clone();
            view.update(cx, |view, cx| view.drop_on_tab(drop, window, cx));
        }
    }

    /// Whether workspace `ws` runs on another host (any terminal of it is an SSH session's):
    /// agent tabs are this Mac's only (spec §1.6).
    pub(crate) fn workspace_is_ssh(&self, ws: WorkspaceId) -> bool {
        let terminals = self.model.terminals(ws);
        self.sessions
            .items()
            .iter()
            .any(|s| terminals.contains(&s.id) && s.ssh.is_some())
    }

    /// Open `launch` `at` a place as `launch_plan_for` says: a provider preset opens a plain
    /// shell (never re-typed on restore) and, once it has opened (after `then`), its agent tab
    /// beside it; any other launch as before.
    pub(crate) fn open_planned(
        &mut self,
        mut launch: Launch,
        at: At,
        then: Option<Opened>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let plan = launch
            .saved
            .preset
            .as_ref()
            .map_or(LaunchPlan::Classic, launch_plan_for);
        let LaunchPlan::ShellThenAgent(provider) = plan else {
            self.open_session_then(launch, at, then, window, cx);
            return;
        };
        launch.saved.preset = None;
        launch.run_preset = false;
        let then: Opened = Box::new(move |this, opened, window, cx| {
            if let Some(then) = then {
                then(this, opened, window, cx);
            }
            if let Some(id) = opened {
                this.agent_beside(id, provider, window, cx);
            }
        });
        self.open_session_then(launch, at, Some(then), window, cx);
    }
}

/// Where a new agent tab starts: where its terminal is now, else where the active terminal is
/// now, else the project (None: your home).
pub fn new_agent_folder(
    terminal_now: Option<PathBuf>,
    active_now: Option<PathBuf>,
    project: Option<PathBuf>,
) -> Option<PathBuf> {
    terminal_now.or(active_now).or(project)
}

/// The scenes' hooks (`ui_shots`).
#[cfg(feature = "ui-shots")]
impl Workspace {
    /// Agent tab `tab`'s status dated `ago` back, so its age label turns soon (as the scenes'
    /// `minutes_old` dates a terminal's). Nothing in the app dates a status back, so it notifies
    /// itself.
    pub(crate) fn shot_agent_since(
        &mut self,
        tab: TabId,
        ago: std::time::Duration,
        cx: &mut Context<Self>,
    ) {
        if let Some(slot) = self.agents.get_mut(&tab) {
            slot.since = Instant::now() - ago;
            cx.notify();
        }
    }
}

/// The file as text for `anchor_in`, read through a bound: None when it can't be read, is over
/// `REFUSE_ABOVE` bytes or isn't text.
fn read_for_notes(path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(fuxx_text::highlight::REFUSE_ABOVE + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > fuxx_text::highlight::REFUSE_ABOVE {
        return None;
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
#[path = "workspace_agent_tests.rs"]
mod tests;
