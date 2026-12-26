//! What runs in each terminal (M11i), from one `ps` table: its program, the agent among them (M11u's watch), and each
//! one's folder as last reported. Must not: name a row (`session_words` does) or write the sessions file.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use fuxx_term::procs::{self, Foreground, Proc, ProgramState, Stable};
use fuxx_ui::platform::reduce_motion::WindowVisible;
use gpui::{App, Context};

use crate::agent_settings::PresetSettings;
use crate::sidebar::SidebarRow;
use crate::workspace::Workspace;
use crate::workspace_git;

/// How often what runs in the terminals (`program_subjects`) is looked up again (one `ps`), at
/// most.
pub(crate) const PROGRAMS_REFRESH: Duration = Duration::from_secs(3);
/// How long after a `ps` that failed (or ran past its cap) the next one runs.
pub(crate) const PROGRAMS_RETRY: Duration = Duration::from_secs(30);

/// The wait before the next `ps` after one that went `ok` (`PROGRAMS_REFRESH`) or failed
/// (`PROGRAMS_RETRY`), from when it began.
pub(crate) fn programs_wait(ok: bool) -> Duration {
    if ok { PROGRAMS_REFRESH } else { PROGRAMS_RETRY }
}

/// What runs in each terminal (M11i), for the status bar's word and an idle row's dot
/// (never its name): read from one `ps` table (`procs::ps_table`, on the background executor)
/// at most every `PROGRAMS_REFRESH`, and kept steady (`Stable`). A terminal never looked up is
/// `Unknown`, not at its prompt.
#[derive(Default)]
pub(crate) struct Programs {
    by_terminal: HashMap<u64, Stable>,
    /// The last table read (the agents' and stopped jobs' checks find a shell's processes in it).
    table: Option<Rc<Vec<Proc>>>,
    /// Nothing is looked up (the UI screenshots set what they show).
    pub frozen: bool,
    /// When `ps` last ran.
    last_run: Option<Instant>,
    /// The last `ps` failed (or ran past its cap): the next waits `PROGRAMS_RETRY`.
    failed: bool,
    /// Whether the 3 s lookup is running (only while a name it gives can be seen).
    ticking: bool,
    /// Each terminal's folder as its shell last reported it (this Mac's), for the sessions file
    /// (M11u: a reopen starts there).
    folders: HashMap<u64, PathBuf>,
    /// The agent (a preset's name) each terminal runs now, for the sessions file (M11u).
    agents: HashMap<u64, String>,
    /// The terminals whose agent was gone at the last reading, by its preset's name: a second
    /// reading confirms its end (`agents_settled`).
    leaving: HashMap<u64, String>,
}

impl Programs {
    /// What terminal `id` is shown running.
    pub fn state(&self, id: u64) -> ProgramState {
        self.by_terminal
            .get(&id)
            .map_or(ProgramState::Unknown, |s| s.shown().clone())
    }

    /// The last `ps` table read; none before the first or after a failed one.
    pub fn table(&self) -> Option<Rc<Vec<Proc>>> {
        self.table.clone()
    }

    /// Show terminal `id` running `state` (the screenshots; nothing is looked up there).
    #[cfg(feature = "ui-shots")]
    pub fn set_for_shots(&mut self, id: u64, state: ProgramState) {
        let mut stable = Stable::new();
        stable.offer(state);
        self.by_terminal.insert(id, stable);
    }

    /// Terminal `id` runs `agent` (nothing is looked up there).
    #[cfg(feature = "ui-shots")]
    pub fn set_agent_for_shots(&mut self, id: u64, agent: &str) {
        self.agents.insert(id, agent.into());
    }

    /// A `ps` table (none: `ps` failed), read for `shells` (each terminal and its shell's pid:
    /// every local one, `ps -A` being system-wide; any other is kept as it was, and only a
    /// closed one is forgotten, by `retain`); true when a terminal's shown program changed. A
    /// failed `ps` keeps the last good answers (and the next waits `PROGRAMS_RETRY`); only the
    /// table goes.
    pub fn take(&mut self, table: Option<Vec<Proc>>, shells: &[(u64, u32)]) -> bool {
        self.failed = table.is_none();
        let Some(table) = table else {
            self.table = None;
            return false;
        };
        let mut changed = false;
        for &(id, shell) in shells {
            let seen = match procs::foreground(&table, shell) {
                Foreground::Prompt => ProgramState::Prompt,
                Foreground::Program(args) => {
                    let name = procs::program_name(&args);
                    if name.is_empty() {
                        ProgramState::Unknown
                    } else {
                        ProgramState::Running(name)
                    }
                }
                Foreground::Unknown => ProgramState::Unknown,
            };
            changed |= self.by_terminal.entry(id).or_default().offer(seen);
        }
        self.table = Some(Rc::new(table));
        changed
    }

    /// How long until `ps` may run again (`programs_wait` after the last run began: 3 s, 30 s
    /// after a failed one), from `now`.
    pub fn wait(&self, now: Instant) -> Duration {
        self.last_run.map_or(Duration::ZERO, |at| {
            programs_wait(!self.failed).saturating_sub(now.saturating_duration_since(at))
        })
    }

    /// Terminal `id`'s shell said it is in `folder`.
    pub fn reported(&mut self, id: u64, folder: PathBuf) {
        self.folders.insert(id, folder);
    }

    /// Where its shell last said it is.
    pub fn folder(&self, id: u64) -> Option<&Path> {
        self.folders.get(&id).map(PathBuf::as_path)
    }

    /// Every terminal's reported folder.
    pub fn folders(&self) -> impl Iterator<Item = &PathBuf> {
        self.folders.values()
    }

    /// The agent terminal `id` runs, by its preset's name.
    pub fn agent(&self, id: u64) -> Option<&str> {
        self.agents.get(&id).map(String::as_str)
    }

    /// A reading of the agents: `now` run one. The terminals whose agent's end is confirmed (`agents_settled`), and
    /// whether what runs changed.
    fn agents_read(
        &mut self,
        now: HashMap<u64, String>,
        stopped: impl Fn(u64, &str) -> bool,
    ) -> (Vec<u64>, bool) {
        let mut leaving = std::mem::take(&mut self.leaving);
        let state = |id| self.state(id);
        let ended = agents_settled(&self.agents, &now, &mut leaving, state, stopped);
        self.leaving = leaving;
        let changed = now != self.agents;
        self.agents = now;
        (ended, changed)
    }

    /// Forget terminals that are gone (by their ids still open).
    pub fn retain(&mut self, open: impl Fn(u64) -> bool) {
        self.by_terminal.retain(|id, _| open(*id));
    }
}

impl Workspace {
    /// Session `i`'s terminal and its shell's pid, if its program can be looked up: a local
    /// one. Not an SSH one (its programs run elsewhere) nor a background-service one (fuxx
    /// doesn't have its shell's pid), nor a lost one.
    fn program_shell(&self, i: usize, cx: &App) -> Option<(u64, u32)> {
        let s = self.sessions.items().get(i)?;
        if s.ssh.is_some() || s.lost {
            return None;
        }
        Some((s.id, s.view.read(cx).working_folder().1?))
    }

    /// The sessions (by place in the list) whose program shows, each once
    /// (`git_branch::subjects`): each row in view's named terminal (an idle row's dot or ring
    /// is its; none with the sidebar hidden), then the terminal the status bar follows (its
    /// status word).
    fn program_subjects(&self) -> Vec<usize> {
        let rows = self.rows_in_view(Instant::now());
        let named = rows.iter().map(|row| match row {
            SidebarRow::Workspace(w) => self.named_terminal(w.workspace),
            SidebarRow::Header(_) => None,
        });
        workspace_git::subjects(named, self.right_sidebar.followed)
            .into_iter()
            .filter_map(|id| self.index_of(id))
            .collect()
    }

    /// The local ones of `program_subjects` with their shell's pid (`program_shell`): while
    /// there are some, the programs' lookup runs.
    fn program_shells(&self, cx: &App) -> Vec<(u64, u32)> {
        self.program_subjects()
            .into_iter()
            .filter_map(|i| self.program_shell(i, cx))
            .collect()
    }

    /// Every local terminal with its shell's pid (`program_shell`): what each table is read
    /// for (`ps -A` is system-wide, so it costs nothing more), so a terminal out of view keeps
    /// its program and shows it at once when it's followed or its row comes into view.
    fn all_program_shells(&self, cx: &App) -> Vec<(u64, u32)> {
        (0..self.sessions.items().len())
            .filter_map(|i| self.program_shell(i, cx))
            .collect()
    }

    /// Whether the programs' lookup should run: the window can be seen (not hidden, minimised
    /// or covered), it isn't frozen, and a local terminal's program shows (`program_shells`).
    fn programs_wanted(&self, cx: &App) -> bool {
        let seen = cx.try_global::<WindowVisible>().is_none_or(|w| w.visible);
        seen && !self.programs.frozen && !self.program_shells(cx).is_empty()
    }

    /// Start the programs' lookup unless it's running or nothing is wanted (`programs_wanted`):
    /// one `ps` on the background executor (capped at 2 s), at most every `PROGRAMS_REFRESH` (also
    /// across restarts), its answer read for every local terminal (`all_program_shells`). It
    /// stops once nothing is wanted, so a hidden or covered window is never woken; `render`
    /// calls it, so showing the window again starts it.
    pub(crate) fn tick_programs(&mut self, cx: &mut Context<Self>) {
        if self.programs.ticking || !self.programs_wanted(cx) {
            return;
        }
        self.programs.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(wait) = this.update(cx, |this, _| this.programs.wait(Instant::now())) else {
                    break;
                };
                if !wait.is_zero() {
                    cx.background_executor().timer(wait).await;
                }
                let wanted = this
                    .update(cx, |this, cx| {
                        this.programs.ticking = this.programs_wanted(cx);
                        if this.programs.ticking {
                            this.programs.last_run = Some(Instant::now());
                        }
                        this.programs.ticking
                    })
                    .unwrap_or(false);
                if !wanted {
                    break;
                }
                let table = cx
                    .background_executor()
                    .spawn(async { procs::ps_table() })
                    .await;
                let took = this.update(cx, |this, cx| {
                    let shells = this.all_program_shells(cx);
                    if this.programs.take(table, &shells) {
                        cx.notify();
                    }
                    // At every good reading (an agent's end is confirmed at the next one): an
                    // agent started or ended, or a row went back to a shell; the sessions file
                    // says so (M11u).
                    if this.programs.table().is_some() && this.note_agents(cx) {
                        cx.notify();
                        this.save_soon(cx);
                    }
                });
                if took.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Note the agents the terminals run now (`programs`, by today's presets); true when one
    /// started or ended (M11u), or a terminal's row went back to a shell. Called at every
    /// reading. A terminal whose agent ended (`agents_settled`: seen gone twice in a row, not
    /// a suspended job) goes back to being a shell (chore, 2026-11-17): the preset that named
    /// its row goes, so its row is named as a fresh shell's is and restoring it starts no
    /// agent. A name you gave it stays. Only local terminals are watched (as M11u's agent
    /// watch): a background-service one has no shell pid here, so its row keeps its preset.
    pub(crate) fn note_agents(&mut self, cx: &App) -> bool {
        let presets = &cx.global::<PresetSettings>().presets;
        let now: HashMap<u64, String> = self
            .sessions
            .items()
            .iter()
            .filter_map(|s| match self.programs.state(s.id) {
                ProgramState::Running(program) => fuxx_agent::presets::agent_for(&program, presets)
                    .map(|p| (s.id, p.name.clone())),
                _ => None,
            })
            .collect();
        let shells: HashMap<u64, u32> = self.all_program_shells(cx).into_iter().collect();
        let table = self.programs.table();
        let stopped = |id: u64, agent: &str| {
            let (Some(&shell), Some(table)) = (shells.get(&id), table.as_deref()) else {
                return false;
            };
            procs::stopped_below(table, shell).iter().any(|name| {
                fuxx_agent::presets::agent_for(name, presets).is_some_and(|p| p.name == agent)
            })
        };
        let (ended, changed) = self.programs.agents_read(now, stopped);
        let mut cleared = false;
        for id in ended {
            if let Some(s) =
                (self.sessions.position(|s| s.id == id)).and_then(|i| self.sessions.get_mut(i))
            {
                cleared |= s.preset.take().is_some();
            }
        }
        changed || cleared
    }
}

/// The terminals whose agent has ended (chore, 2026-11-17): an agent then (`before`, M11u's
/// `Programs::agents`) and none now (`now`), with what's in front known again (`state`: the shell, or
/// another program). Their rows go back to being shells: the preset that named them goes.
fn agents_ended(
    before: &HashMap<u64, String>,
    now: &HashMap<u64, String>,
    state: impl Fn(u64) -> ProgramState,
) -> Vec<u64> {
    before
        .keys()
        .copied()
        .filter(|id| !now.contains_key(id) && state(*id) != ProgramState::Unknown)
        .collect()
}

/// One reading of M11u's agent watch (chore, 2026-11-17): the terminals whose agent's end is
/// confirmed now. `leaving` holds those whose agent was gone at the last reading (by its
/// preset's name); an end is confirmed when it is still gone at the next one, with what's in
/// front known (`state`) and no stopped job of that agent below the shell (`stopped`: Ctrl-Z),
/// so a looping preset or a suspended agent keeps its name.
fn agents_settled(
    before: &HashMap<u64, String>,
    now: &HashMap<u64, String>,
    leaving: &mut HashMap<u64, String>,
    state: impl Fn(u64) -> ProgramState,
    stopped: impl Fn(u64, &str) -> bool,
) -> Vec<u64> {
    let mut ended = Vec::new();
    // Gone at the last reading: back, or its front unknown, it's kept; suspended, still
    // waited on; still gone, it ended.
    leaving.retain(|&id, agent| {
        if now.contains_key(&id) || state(id) == ProgramState::Unknown {
            return false;
        }
        if stopped(id, agent) {
            return true;
        }
        ended.push(id);
        false
    });
    for id in agents_ended(before, now, &state) {
        leaving.insert(id, before[&id].clone());
    }
    ended
}

#[cfg(test)]
#[path = "programs_tests.rs"]
mod tests;
