//! What an agent can say about itself without a conversation (M11ak): its models, its slash
//! commands and its usage limits, read by short probe processes and kept per agent and folder
//! for the agent box's menus (M11p: a probe starts from a tab opening, a folder change or a menu
//! opening, never from drawing; there is no timer).

use futures::channel::mpsc;
use fuxx_agent::agent_process::{self, ProcessEvent};
use fuxx_agent::providers::{Catalog, CommandKind, Probe, Provider, RateLimit, UsageGroup};
use gpui::{App, BorrowAppContext, Global};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long a usage reading is kept before the next menu opening reads it again.
pub const USAGE_FRESH: Duration = Duration::from_secs(60);

/// How often the usage is read again in the background while the window is seen (M11ap).
pub const USAGE_REFRESH: Duration = Duration::from_secs(5 * 60);

/// Whether background usage reads are wanted at all: the window seen and the status bar (which
/// shows them) on (the review's finding 4).
pub fn reads_wanted(window_seen: bool, bar_shown: bool) -> bool {
    window_seen && bar_shown
}

/// The line under kept numbers whose refresh failed: `Couldn't refresh · updated 12m ago`
/// (none when the last read worked).
pub fn stale_note(failed: bool, ago_secs: Option<u64>) -> Option<String> {
    let ago = ago_secs?;
    failed.then(|| match ago {
        0..60 => "Couldn't refresh \u{b7} updated just now".to_string(),
        s => format!("Couldn't refresh \u{b7} updated {}m ago", s / 60),
    })
}

/// Whether the background usage read is due: never read, or read `USAGE_REFRESH` ago, and the
/// window is seen (a hidden window reads nothing).
pub fn refresh_due(last: Option<Instant>, now: Instant, seen: bool) -> bool {
    seen && last.is_none_or(|at| now.saturating_duration_since(at) >= USAGE_REFRESH)
}
/// The longest a probe (or all of one list's probes together) may run before it is killed.
pub const PROBE_DEADLINE: Duration = Duration::from_secs(30);
/// How long a killed probe is waited for, so its process is gone when `run_probe` returns.
const REAP_WAIT: Duration = Duration::from_secs(2);

/// A list being read, read, or failed to read (the reason, for the log; the menu says
/// "Couldn't read the list").
#[derive(Clone, Debug, PartialEq)]
pub enum Lookup<T> {
    Loading,
    Ready(T),
    Failed(String),
}

/// What is known about each agent. A global, so a menu draws what is there and a tab (or a
/// finished probe) updates it; observers are told on every update.
#[derive(Default)]
pub struct Catalogs {
    catalogs: HashMap<(String, PathBuf), Lookup<Catalog>>,
    usage: HashMap<String, (Lookup<Vec<UsageGroup>>, Instant)>,
    limits: HashMap<String, Vec<RateLimit>>,
    /// When each limit was last said (by agent and limit name): a live value newer than the
    /// last `/usage` reading wins over it (M11ap).
    limits_seen: HashMap<(String, String), Instant>,
    /// The last reading that worked, and when: kept while the next one is read or fails, so
    /// numbers never blank out (M11ap).
    usage_ready: HashMap<String, (Vec<UsageGroup>, Instant)>,
    known_folders: HashMap<String, Lookup<Vec<PathBuf>>>,
    /// Each agent's reading round: a switch of its active account starts a new one, and a reading of an older round is
    /// dropped (M11aw review).
    usage_rounds: HashMap<String, u64>,
}

impl Global for Catalogs {}

impl Catalogs {
    fn key(agent: &str, folder: &Path) -> (String, PathBuf) {
        (agent.to_string(), folder.to_path_buf())
    }

    pub fn catalog(&self, agent: &str, folder: &Path) -> Option<&Lookup<Catalog>> {
        self.catalogs.get(&Self::key(agent, folder))
    }

    /// Mark the catalog loading; false when it already is, or is read (a failure is tried again).
    pub fn begin_catalog(&mut self, agent: &str, folder: &Path) -> bool {
        let key = Self::key(agent, folder);
        if matches!(
            self.catalogs.get(&key),
            Some(Lookup::Loading | Lookup::Ready(_))
        ) {
            return false;
        }
        self.catalogs.insert(key, Lookup::Loading);
        true
    }

    pub fn set_catalog(&mut self, agent: &str, folder: &Path, found: Lookup<Catalog>) {
        self.catalogs.insert(Self::key(agent, folder), found);
    }

    /// A catalog still loading becomes failed (its asker's process ended, or the tab closed,
    /// without an answer); true if it was. One read, or never asked, is left alone.
    pub fn fail_catalog_if_loading(&mut self, agent: &str, folder: &Path, why: &str) -> bool {
        match self.catalogs.get_mut(&Self::key(agent, folder)) {
            Some(found @ Lookup::Loading) => {
                *found = Lookup::Failed(why.to_string());
                true
            }
            _ => false,
        }
    }

    /// The commands named in `skills` are skills (`Event::Skills`), not plain commands.
    pub fn mark_skills(&mut self, agent: &str, folder: &Path, skills: &[String]) {
        if let Some(Lookup::Ready(catalog)) = self.catalogs.get_mut(&Self::key(agent, folder)) {
            for command in &mut catalog.commands {
                if skills.contains(&command.name) {
                    command.kind = CommandKind::Skill;
                }
            }
        }
    }

    /// The usage as of `now`: None when there is none, or it is `USAGE_FRESH` old.
    pub fn usage(&self, agent: &str, now: Instant) -> Option<&Lookup<Vec<UsageGroup>>> {
        self.usage
            .get(agent)
            .filter(|(_, at)| now.saturating_duration_since(*at) < USAGE_FRESH)
            .map(|(found, _)| found)
    }

    /// The usage last read (or being read), however old: what the open View Usage panel keeps
    /// showing. `usage` says whether it is still fresh.
    pub fn usage_last(&self, agent: &str) -> Option<&Lookup<Vec<UsageGroup>>> {
        self.usage.get(agent).map(|(found, _)| found)
    }

    /// Mark the usage loading; false when a fresh reading is loading or read (a failure, or a
    /// stale reading, is tried again).
    pub fn begin_usage(&mut self, agent: &str, now: Instant) -> bool {
        if matches!(
            self.usage(agent, now),
            Some(Lookup::Loading | Lookup::Ready(_))
        ) {
            return false;
        }
        self.usage.insert(agent.to_string(), (Lookup::Loading, now));
        true
    }

    /// When the last good reading came (the popover's "Updated … ago").
    pub fn usage_ready_at(&self, agent: &str) -> Option<Instant> {
        self.usage_ready.get(agent).map(|(_, at)| *at)
    }

    /// When the usage was last asked for or read (whatever came of it).
    pub fn usage_read_at(&self, agent: &str) -> Option<Instant> {
        self.usage.get(agent).map(|(_, at)| *at)
    }

    pub fn set_usage(&mut self, agent: &str, found: Lookup<Vec<UsageGroup>>, now: Instant) {
        if let Lookup::Ready(groups) = &found {
            self.usage_ready
                .insert(agent.to_string(), (groups.clone(), now));
        }
        self.usage.insert(agent.to_string(), (found, now));
    }

    /// `agent`'s reading round now (`set_usage_of`).
    pub fn usage_round(&self, agent: &str) -> u64 {
        self.usage_rounds.get(agent).copied().unwrap_or_default()
    }

    /// A reading begun in round `round`: kept only if no switch came since.
    pub fn set_usage_of(
        &mut self,
        agent: &str,
        round: u64,
        found: Lookup<Vec<UsageGroup>>,
        now: Instant,
    ) {
        if round == self.usage_round(agent) {
            self.set_usage(agent, found, now);
        }
    }

    /// Drop all `agent`'s usage (its active account changed: M11aw); a reading on its way is dropped when it lands.
    pub fn forget_usage(&mut self, agent: &str) {
        *self.usage_rounds.entry(agent.to_string()).or_default() += 1;
        self.usage.remove(agent);
        self.usage_ready.remove(agent);
        self.limits.remove(agent);
        self.limits_seen.retain(|(a, _), _| a != agent);
    }

    /// Keep what the agent said about a limit, in place of what it said about that limit before.
    pub fn note_limit(&mut self, agent: &str, limit: RateLimit) {
        self.note_limit_at(agent, limit, Instant::now());
    }

    /// `note_limit`, said `now`.
    pub fn note_limit_at(&mut self, agent: &str, limit: RateLimit, now: Instant) {
        self.limits_seen
            .insert((agent.to_string(), limit.limit.clone()), now);
        let limits = self.limits.entry(agent.to_string()).or_default();
        match limits.iter_mut().find(|l| l.limit == limit.limit) {
            Some(known) => *known = limit,
            None => limits.push(limit),
        }
    }

    pub fn limits(&self, agent: &str) -> &[RateLimit] {
        self.limits.get(agent).map_or(&[], Vec::as_slice)
    }

    /// The agent's usage now (M11ap): the last `/usage` reading, with each live window the agent
    /// said since (Claude's stream) in place of its limit; with no reading yet, the live windows
    /// alone. None when there is neither.
    pub fn live_usage(&self, agent: &str) -> Option<Vec<UsageGroup>> {
        self.live_usage_at(agent, fuxx_base::clock::now_unix() as i64)
    }

    /// `live_usage` at `now_unix`: a limit whose reset has passed counts as unused (its last
    /// number is from before the reset; the review's finding 5).
    pub fn live_usage_at(&self, agent: &str, now_unix: i64) -> Option<Vec<UsageGroup>> {
        use fuxx_agent::providers::{Reset, UsageLimit};
        let (mut groups, read_at) = match self.usage_ready.get(agent) {
            Some((groups, at)) => (groups.clone(), Some(*at)),
            None => (Vec::new(), None),
        };
        for limit in self.limits(agent) {
            let Some(used) = limit.used_pct else {
                continue;
            };
            let seen = self
                .limits_seen
                .get(&(agent.to_string(), limit.limit.clone()))
                .copied();
            if read_at.is_some_and(|read| seen.is_none_or(|seen| seen <= read)) {
                continue;
            }
            let fresh = UsageLimit::Read {
                name: limit.limit.clone(),
                left_pct: 100 - used.min(100),
                resets: limit.resets_at.map(Reset::At),
            };
            let known = groups
                .iter_mut()
                .flat_map(|g| g.limits.iter_mut())
                .find(|l| matches!(l, UsageLimit::Read { name, .. } if *name == limit.limit));
            match known {
                Some(l) => *l = fresh,
                None => match groups.first_mut() {
                    Some(g) => g.limits.push(fresh),
                    None => groups.push(UsageGroup {
                        name: String::new(),
                        about: None,
                        limits: vec![fresh],
                    }),
                },
            }
        }
        for limit in groups.iter_mut().flat_map(|g| g.limits.iter_mut()) {
            if let UsageLimit::Read {
                left_pct, resets, ..
            } = limit
                && matches!(resets, Some(Reset::At(at)) if *at <= now_unix)
            {
                *left_pct = 100;
                *resets = None;
            }
        }
        (!groups.is_empty()).then_some(groups)
    }

    /// The folders the agent itself knows (its own project list), once read.
    pub fn known_folders(&self, agent: &str) -> Option<&Lookup<Vec<PathBuf>>> {
        self.known_folders.get(agent)
    }

    pub fn set_known_folders(&mut self, agent: &str, found: Lookup<Vec<PathBuf>>) {
        self.known_folders.insert(agent.to_string(), found);
    }
}

/// Run `probe` in `cwd` (`PATH` = `path_env`): its stdout up to the line `until` accepts (or to
/// the end). Err on a spawn failure, a non-zero exit with nothing read, or past `deadline` (its
/// process group is killed, and waited for).
pub fn run_probe(
    probe: &Probe,
    cwd: &Path,
    path_env: Option<&str>,
    deadline: Duration,
) -> Result<String, String> {
    run_probe_stoppable(
        probe,
        cwd,
        path_env,
        deadline,
        &std::sync::atomic::AtomicBool::new(false),
    )
}

/// `run_probe`, stopped (its process group killed) as soon as `stop` is set: Err("stopped")
/// (M11aq: ✦'s Esc).
pub fn run_probe_stoppable(
    probe: &Probe,
    cwd: &Path,
    path_env: Option<&str>,
    deadline: Duration,
    stop: &std::sync::atomic::AtomicBool,
) -> Result<String, String> {
    let (tx, mut rx) = mpsc::unbounded();
    let process = agent_process::spawn(&probe.argv, cwd, path_env, &probe.env, tx);
    for line in &probe.stdin {
        process.send(line.clone());
    }
    let started = Instant::now();
    let mut lines: Vec<String> = Vec::new();
    let finish = loop {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            break Err("stopped".to_string());
        }
        if started.elapsed() >= deadline {
            break Err("it took too long".to_string());
        }
        match rx.try_recv() {
            Ok(ProcessEvent::Line(line)) => {
                let last = probe.until.is_some_and(|until| until(&line));
                lines.push(line);
                if last {
                    break Ok(());
                }
            }
            Ok(ProcessEvent::SpawnFailed(why)) => return Err(why),
            Ok(ProcessEvent::Exited { code, stderr_tail }) => {
                if lines.is_empty() && code != Some(0) {
                    let said = stderr_tail.trim();
                    break Err(if said.is_empty() {
                        format!(
                            "it exited ({})",
                            code.map_or("killed".into(), |c| c.to_string())
                        )
                    } else {
                        said.to_string()
                    });
                }
                break Ok(());
            }
            Ok(ProcessEvent::Ended { .. } | ProcessEvent::ErrLine(_) | ProcessEvent::Answered) => {}
            Err(mpsc::TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => break Ok(()),
        }
    };
    if !process.reaped() {
        process.kill();
        let waited = Instant::now();
        while !process.reaped() && waited.elapsed() < REAP_WAIT {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    finish.map(|()| lines.join("\n"))
}

/// The login `PATH`, as a tab's boot reads it. Blocks the first time: background only.
pub(crate) fn login_path() -> Option<String> {
    crate::workspace_ssh::login_env().and_then(|env| {
        env.iter()
            .find(|(k, _)| k == "PATH")
            .map(|(_, v)| v.clone())
    })
}

/// Update the cache and tell its observers.
fn with_catalogs<R>(cx: &mut App, f: impl FnOnce(&mut Catalogs) -> R) -> R {
    cx.update_default_global(|catalogs: &mut Catalogs, _| f(catalogs))
}

/// Put `found` for `agent` in `folder` into the cache (a tab's own process answered).
pub fn store_catalog(agent: &str, folder: &Path, found: Lookup<Catalog>, cx: &mut App) {
    with_catalogs(cx, |c| c.set_catalog(agent, folder, found));
}

/// Fail `agent`'s catalog for `folder` if it is still loading (see `fail_catalog_if_loading`).
pub fn fail_catalog_if_loading(agent: &str, folder: &Path, why: &str, cx: &mut App) {
    with_catalogs(cx, |c| {
        c.fail_catalog_if_loading(agent, folder, why);
    });
}

/// Every probe of `provider`'s catalog, in `folder`, sharing one deadline. A probe that fails
/// leaves its output empty (agy's models stand without its commands); all failing is the
/// first one's reason.
fn read_catalog_of(
    provider: &dyn Provider,
    folder: &Path,
    path: Option<&str>,
) -> Result<Catalog, String> {
    let probes = provider.catalog_probes();
    if probes.is_empty() {
        return Err("no list".into());
    }
    let started = Instant::now();
    let mut outputs = Vec::new();
    let mut first_error = None;
    for probe in &probes {
        let left = PROBE_DEADLINE.saturating_sub(started.elapsed());
        match run_probe(probe, folder, path, left) {
            Ok(out) => outputs.push(out),
            Err(why) => {
                first_error.get_or_insert(why);
                outputs.push(String::new());
            }
        }
    }
    match first_error {
        Some(why) if outputs.iter().all(String::is_empty) => Err(why),
        _ => provider.read_catalog(&outputs),
    }
}

/// Read `provider`'s catalog for `folder` in the background (unless it is loading or read).
pub fn load_catalog(provider: &'static dyn Provider, folder: PathBuf, cx: &mut App) {
    let agent = provider.catalog_key();
    if !with_catalogs(cx, |c| c.begin_catalog(&agent, &folder)) {
        return;
    }
    cx.spawn(async move |cx| {
        let probe_folder = folder.clone();
        let found = cx
            .background_executor()
            .spawn(async move { read_catalog_of(provider, &probe_folder, login_path().as_deref()) })
            .await;
        let found = match found {
            Ok(catalog) => Lookup::Ready(catalog),
            Err(why) => Lookup::Failed(why),
        };
        cx.update(|cx| store_catalog(&agent, &folder, found, cx));
    })
    .detach();
}

/// Read `provider`'s usage limits in the background (unless a fresh reading is loading or read).
pub fn load_usage(provider: &'static dyn Provider, folder: PathBuf, cx: &mut App) {
    let agent = provider.info().name;
    let Some(mut probe) = provider.usage_probe() else {
        return;
    };
    // Read from the agent's active account (M11aw).
    probe.env.extend(crate::accounts::active_env(agent, cx));
    if !with_catalogs(cx, |c| c.begin_usage(agent, Instant::now())) {
        return;
    }
    let round = with_catalogs(cx, |c| c.usage_round(agent));
    cx.spawn(async move |cx| {
        let found = cx
            .background_executor()
            .spawn(async move {
                run_probe(&probe, &folder, login_path().as_deref(), PROBE_DEADLINE)
                    .and_then(|out| provider.read_usage(&out))
            })
            .await;
        let found = match found {
            Ok(groups) => Lookup::Ready(groups),
            Err(why) => Lookup::Failed(why),
        };
        cx.update(|cx| with_catalogs(cx, |c| c.set_usage_of(agent, round, found, Instant::now())));
    })
    .detach();
}

/// `agent`'s active account changed (M11aw): its usage is read again from the new one.
pub fn forget_usage(agent: &str, cx: &mut App) {
    with_catalogs(cx, |c| c.forget_usage(agent));
    let home = fuxx_base::paths::home().unwrap_or_default();
    if let Some(&provider) = fuxx_agent::providers::all()
        .iter()
        .find(|p| p.info().name == agent)
    {
        load_usage(provider, home, cx);
    }
}

/// Read the folders `provider` itself knows (`Provider::known_folders`, under your home) in the
/// background, once per app run.
pub fn load_known_folders(provider: &'static dyn Provider, cx: &mut App) {
    let agent = provider.info().name;
    let started = with_catalogs(cx, |c| {
        let fresh = c.known_folders(agent).is_none();
        if fresh {
            c.set_known_folders(agent, Lookup::Loading);
        }
        fresh
    });
    if !started {
        return;
    }
    cx.spawn(async move |cx| {
        let found = cx
            .background_executor()
            .spawn(async move {
                fuxx_base::paths::home()
                    .map(|home| provider.known_folders(&home))
                    .unwrap_or_default()
            })
            .await;
        cx.update(|cx| with_catalogs(cx, |c| c.set_known_folders(agent, Lookup::Ready(found))));
    })
    .detach();
}

#[cfg(test)]
#[path = "agent_catalog_tests.rs"]
mod tests;
