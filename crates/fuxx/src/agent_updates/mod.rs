//! Agent updates (M11bk): each installed agent's version against the newest one, shown in Settings → Agents and kept up to
//! date. The rules are `fuxx_agent::updates`'; here are the one global (`AgentUpdates`), when to check (`schedule`), the
//! programs and the network (`host`), one update and the tabs that wait for it (`runner`), new models (`news`), what a row says (`model`) and
//! the group on the Agents page (`view`). Must not: name an agent; run anything on the UI thread.

mod host;
mod model;
pub(crate) mod news;
mod runner;
mod schedule;
mod view;

use fuxx_agent::updates::{Done, Offer, UpdatesState, offer};
use fuxx_base::clock::now_unix;
use fuxx_plugins::fetch::Curl;
use gpui::{App, Global};
use news::Again;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(crate) use model::{AgentRow, Doing, Why};
pub(crate) use runner::{By, held, update};
pub(crate) use schedule::start;
pub(crate) use view::UpdatesGroup;

/// What is known about the installed agents' versions, and what is kept between launches.
#[derive(Default)]
pub(crate) struct AgentUpdates {
    /// The installed agents, in the page's order.
    rows: Vec<AgentRow>,
    state: UpdatesState,
    /// Where the state is saved; none: it isn't (a scene, a test, another fuxx's file).
    file: Option<PathBuf>,
    /// The updates asked for and not ended, and by whom.
    wanted: BTreeMap<&'static str, By>,
    /// The program being updated: nothing starts it, and what is sent to its tabs waits.
    held: Option<&'static str>,
    /// The agents still being looked at.
    looking: usize,
    /// A save waits for the one being written.
    unsaved: bool,
    saving: bool,
    /// Nothing is looked up (a scene's rows).
    frozen: bool,
}

impl Global for AgentUpdates {}

impl AgentUpdates {
    pub(crate) fn rows(&self) -> &[AgentRow] {
        &self.rows
    }

    /// The first look at the programs still runs.
    pub(crate) fn first_look(&self) -> bool {
        self.rows.is_empty() && self.looking > 0
    }

    fn row(&mut self, agent: &str) -> Option<&mut AgentRow> {
        self.rows.iter_mut().find(|r| r.agent == agent)
    }

    /// A scene's rows (none: the first look still runs): nothing is looked up or saved.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn fixed(rows: Vec<AgentRow>) -> Self {
        AgentUpdates {
            looking: usize::from(rows.is_empty()),
            rows,
            frozen: true,
            ..Self::default()
        }
    }

    /// A scene's update of `program` starts (none: it ends).
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_hold(&mut self, program: Option<&'static str>) {
        self.held = program;
    }

    fn now_doing(&mut self, agent: &str, doing: Doing) {
        if let Some(row) = self.row(agent) {
            row.doing = doing;
        }
    }

    /// The updates fuxx may do by itself at `now`.
    fn due_by_itself(&self, now: u64) -> Vec<&'static str> {
        let may = |row: &&AgentRow| {
            let newer = matches!(row.offer, Offer::Newer { by_itself, .. } if by_itself);
            newer && model::may_retry(self.state.failed_at.get(row.agent).copied(), now)
        };
        self.rows.iter().filter(may).map(|r| r.agent).collect()
    }

    /// `agent`'s update ended as `done` says, at `now`.
    fn ended(&mut self, agent: &'static str, done: Done, now: u64) {
        let by = self.wanted.remove(agent);
        match &done {
            Done::PutBack { bad, .. } => {
                self.state.bad.insert(agent.into(), *bad);
            }
            Done::Failed(_) if by == Some(By::Itself) => {
                self.state.failed_at.insert(agent.into(), now);
            }
            Done::Updated(_) | Done::Same => {
                self.state.failed_at.remove(agent);
            }
            Done::Failed(_) => {}
        }
        let Some(row) = self.row(agent) else {
            return;
        };
        if let Done::Updated(to) = done {
            row.now = Some(to);
            if !row.updates.by_itself {
                row.offer = Offer::UpToDate;
            }
        }
        row.doing = Doing::Ended(done);
    }

    /// What was found for `agent` (none: it isn't installed) becomes its row; an update under way keeps its words. Its
    /// program, when its version changed since the last look.
    fn found(&mut self, agent: &'static str, found: Option<host::Found>) -> Option<&'static str> {
        self.looking = self.looking.saturating_sub(1);
        let Some(found) = found else {
            self.rows.retain(|r| r.agent != agent);
            return None;
        };
        let bad = self.state.bad.get(agent).copied();
        let offer = match (found.now, found.latest) {
            (None, _) => Offer::UpToDate,
            (Some(now), Ok(latest)) => offer(now, latest, &found.owner, found.updates, bad),
            (Some(_), Err(_)) if found.updates.by_itself => Offer::UpdatesItself,
            (Some(_), Err(_)) => Offer::UpToDate,
        };
        let row = AgentRow {
            agent,
            updates: found.updates,
            now: found.now,
            owner: found.owner,
            offer,
            offline: found.latest.is_err(),
            doing: Doing::Nothing,
        };
        match self.row(agent) {
            Some(known) if known.doing.under_way() => None,
            Some(known) => {
                let changed = known.now != row.now;
                *known = row;
                changed.then_some(found.updates.program)
            }
            None => {
                self.rows.push(row);
                self.rows.sort_by_key(|r| place(r.agent));
                None
            }
        }
    }
}

/// Where `agent` stands on the page.
fn place(agent: &str) -> usize {
    let all = fuxx_agent::providers::acp::updatable();
    all.iter()
        .position(|(a, _)| *a == agent)
        .unwrap_or(all.len())
}

/// Reads the state file: before the window, so the first model lists already meet what was seen.
pub(crate) fn init(cx: &mut App) {
    let (state, file) = match host::state_file() {
        Some(file) => host::load(file),
        None => (UpdatesState::default(), None),
    };
    cx.set_global(AgentUpdates {
        state,
        file,
        ..AgentUpdates::default()
    });
    crate::agent_catalog::tell_lists(news::heard, cx);
}

/// Looks up each agent's version and the newest one, unless a look runs or `why` says it's too soon.
pub(crate) fn check(why: Why, cx: &mut App) {
    let Some(updates) = cx.try_global::<AgentUpdates>() else {
        return;
    };
    let soon = !model::due(why, updates.state.last_check, now_unix());
    if updates.frozen || updates.looking > 0 || (soon && !updates.rows.is_empty()) {
        return;
    }
    let agents = fuxx_agent::providers::acp::updatable();
    let updates = cx.global_mut::<AgentUpdates>();
    updates.looking = agents.len();
    updates.state.last_check = Some(now_unix());
    for row in updates.rows.iter_mut().filter(|r| !r.doing.under_way()) {
        row.doing = Doing::Checking;
    }
    save(cx);
    for (agent, provider) in agents {
        let Some(updates) = provider.updates() else {
            continue;
        };
        cx.spawn(async move |cx| {
            let look = async move {
                let path = crate::agent_catalog::login_path();
                host::look(updates, path.as_deref(), &Curl)
            };
            let found = cx.background_executor().spawn(look).await;
            cx.update(|cx| {
                let updates = cx.global_mut::<AgentUpdates>();
                let changed = updates.found(agent, found);
                let last = updates.looking == 0;
                if let Some(program) = changed {
                    news::read_again(Again::Program(program), cx);
                }
                if last {
                    runner::update_by_itself(cx);
                }
            });
        })
        .detach();
    }
}

/// Saves the state off the UI thread, one write at a time (the newest last).
fn save(cx: &mut App) {
    let updates = cx.global_mut::<AgentUpdates>();
    let Some(file) = updates.file.clone() else {
        return;
    };
    updates.unsaved = true;
    if std::mem::replace(&mut updates.saving, true) {
        return;
    }
    cx.spawn(async move |cx| {
        while let Some(json) = cx.update(|cx| {
            let updates = cx.global_mut::<AgentUpdates>();
            updates.saving = std::mem::take(&mut updates.unsaved);
            updates.saving.then(|| updates.state.to_json())
        }) {
            let file = file.clone();
            let write = async move { host::save(&file, &json) };
            cx.background_executor().spawn(write).await;
        }
    })
    .detach();
}

#[cfg(test)]
mod tests;
