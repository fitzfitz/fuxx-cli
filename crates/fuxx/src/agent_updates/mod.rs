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

use fuxx_agent::updates::{Done, Failed, Offer, UpdatesState, offer};
use fuxx_base::clock::now_unix;
use fuxx_base::version::Version;
use fuxx_plugins::fetch::Curl;
use gpui::{App, Global};
use news::Again;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(crate) use model::{AgentRow, Doing, Why};
pub(crate) use runner::{By, held, update};
#[cfg(feature = "ui-shots")]
pub(crate) use runner::{all_rest, release, shot_begin};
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
    /// How many updates of each ended: a look begun before the last one says nothing any more.
    ended: BTreeMap<&'static str, usize>,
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
            let failed = self.state.failed.get(row.agent).map(|f| f.at);
            newer && model::may_retry(failed, now)
        };
        self.rows.iter().filter(may).map(|r| r.agent).collect()
    }

    /// `agent`'s update ended as `done` says, at `at`, its version being `now`.
    fn ended(&mut self, agent: &'static str, done: Done, now: Option<Version>, at: u64) {
        let by = self.wanted.remove(agent);
        *self.ended.entry(agent).or_default() += 1;
        self.state.begun.remove(agent);
        let offered = self.row(agent).and_then(|row| row.newer());
        match &done {
            Done::PutBack { bad, .. } => {
                self.state.bad.insert(agent.into(), *bad);
            }
            Done::Failed(why) if by != Some(By::You) => {
                let failed = Failed {
                    at,
                    to: offered,
                    why: why.clone(),
                };
                self.state.failed.insert(agent.into(), failed);
            }
            Done::Updated(_) | Done::Same => {
                self.state.failed.remove(agent);
            }
            Done::Failed(_) | Done::Stuck(_) => {}
        }
        let Some(row) = self.row(agent) else {
            return;
        };
        row.now = now;
        if now.zip(offered).is_some_and(|(now, to)| now >= to) {
            row.offer = Offer::UpToDate;
        }
        row.doing = Doing::Nothing;
        // Nothing newer: what the row offers says it, unless it offers something else.
        let said = done != Done::Same || matches!(row.offer, Offer::UpdatesItself);
        row.ended = said.then_some(done);
    }

    /// How many of `agent`'s updates ended: `found` is told it as its look began.
    fn looks_from(&self, agent: &str) -> usize {
        self.ended.get(agent).copied().unwrap_or_default()
    }

    /// `agent` is here, its newest version not asked for yet: a row of its own at once.
    fn seen(&mut self, agent: &'static str, here: &host::Here) {
        if self.row(agent).is_none() {
            self.add(AgentRow {
                agent,
                updates: here.updates,
                now: here.now,
                owner: here.owner.clone(),
                offer: Offer::UpToDate,
                offline: false,
                doing: Doing::Checking,
                ended: None,
            });
        }
    }

    fn add(&mut self, row: AgentRow) {
        self.rows.push(row);
        self.rows.sort_by_key(|r| place(r.agent));
    }

    /// What a look begun after `began` updates (`looks_from`) found for `agent` (none: it isn't installed) becomes its row;
    /// one whose update waits keeps its words and gets the rest, one being updated isn't touched. Its program, when its
    /// version changed since the last look.
    fn found(
        &mut self,
        agent: &'static str,
        began: usize,
        found: Option<(host::Here, host::Latest)>,
    ) -> Option<&'static str> {
        self.looking = self.looking.saturating_sub(1);
        let known = self.row(agent).cloned();
        let doing = known.as_ref().map_or(Doing::Nothing, |r| r.doing.clone());
        if doing == Doing::Updating || began != self.looks_from(agent) {
            return None;
        }
        let Some((here, latest)) = found else {
            if !doing.under_way() {
                self.rows.retain(|r| r.agent != agent);
            }
            return None;
        };
        let bad = self.state.bad.get(agent).copied();
        let offer = match (here.now, &latest, &known) {
            // Out of reach: an update that waits still knows where it goes.
            (_, Err(()), Some(row)) if doing.under_way() => row.offer,
            (Some(_), Err(()), _) if here.updates.by_itself => Offer::UpdatesItself,
            (None, ..) | (_, Err(()), _) => Offer::UpToDate,
            (Some(now), Ok(latest), _) => offer(now, *latest, &here.owner, here.updates, bad),
        };
        let mut row = AgentRow {
            agent,
            updates: here.updates,
            now: here.now,
            owner: here.owner,
            offer,
            offline: latest.is_err(),
            doing: if doing.under_way() {
                doing
            } else {
                Doing::Nothing
            },
            ended: None,
        };
        row.ended = self.still_wrong(&row, known.as_ref());
        let changed = known.as_ref().is_some_and(|k| k.now != row.now);
        self.rows.retain(|r| r.agent != agent);
        self.add(row);
        changed.then_some(here.updates.program)
    }

    /// What went wrong with the version `row` offers, still worth saying: kept over checks, and an automatic one's over
    /// launches.
    fn still_wrong(&self, row: &AgentRow, known: Option<&AgentRow>) -> Option<Done> {
        if let (Some(to), Some(back)) = (row.newer(), row.now) {
            if self.state.bad.get(row.agent) == Some(&to) {
                return Some(Done::PutBack { bad: to, back });
            }
            let failed = self.state.failed.get(row.agent);
            if let Some(failed) = failed.filter(|f| f.to == Some(to)) {
                return Some(Done::Failed(failed.why.clone()));
            }
        }
        let same = known.filter(|k| k.offer == row.offer && k.now == row.now);
        let ended = same.and_then(|k| k.ended.clone());
        ended.filter(|done| matches!(done, Done::Failed(_) | Done::Stuck(_)))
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
    listen(cx);
}

/// Hears every list an agent gives, and keeps short questions off a program being replaced.
pub(crate) fn listen(cx: &mut App) {
    crate::agent_catalog::tell_lists(news::heard, held, cx);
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
        let began = cx.global::<AgentUpdates>().looks_from(agent);
        cx.spawn(async move |cx| {
            let look = async move {
                let path = crate::agent_catalog::login_path();
                host::here(updates, path.as_deref())
            };
            let here = cx.background_executor().spawn(look).await;
            // Its version first: the network may take its time.
            if let Some(here) = &here {
                cx.update(|cx| cx.global_mut::<AgentUpdates>().seen(agent, here));
            }
            let ask = async move { here.map(|h| (h, host::latest(updates, &Curl))) };
            let found = cx.background_executor().spawn(ask).await;
            cx.update(|cx| {
                let updates = cx.global_mut::<AgentUpdates>();
                let changed = updates.found(agent, began, found);
                let last = updates.looking == 0;
                if let Some(program) = changed {
                    news::read_again(Again::Program(program), cx);
                }
                if last {
                    runner::settle_begun(cx);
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
