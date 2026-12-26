//! One update from the app's side: hold what is sent to the agent's tabs, put them to sleep (all of them, or none while one
//! works), update off the UI thread, let go. One at a time; an update that has to wait looks again each minute.

use super::model::{Step, next_step};
use super::news::{Again, read_again};
use super::{AgentRow, AgentUpdates, Doing, host, save, schedule};
use crate::agent_tab::{AgentTab, Rest};
use crate::workspace_agent::agent_tabs_everywhere;
use fuxx_agent::updates::{Begun, Done, Offer, carry_out, settle};
use fuxx_base::clock::now_unix;
use fuxx_term::procs::{Proc, ps_table};
use gpui::{App, AsyncApp, Entity};
use std::time::Duration;

/// Who asked for an update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// The button.
    You,
    /// fuxx, by itself.
    Itself,
    /// fuxx closed in the middle of it: what it left is checked, and undone if it doesn't work.
    Begun,
}

/// How long an update waits before it looks at the tabs again.
const TABS_AGAIN: Duration = Duration::from_secs(60);
/// How long it waits for another one to end before it looks again.
const TURN_AGAIN: Duration = Duration::from_secs(1);

/// Whether `program` is being updated: nothing may start it, and what is sent to its tabs waits.
pub(crate) fn held(program: &str, cx: &App) -> bool {
    let updates = cx.try_global::<AgentUpdates>();
    updates.is_some_and(|u| u.held == Some(program))
}

/// Updates `agent` as soon as its tabs rest; one already asked for goes on (yours, if you press while fuxx waits).
pub(crate) fn update(agent: &'static str, by: By, cx: &mut App) {
    if !cx.has_global::<AgentUpdates>() {
        return;
    }
    let updates = cx.global_mut::<AgentUpdates>();
    let known = updates.wanted.contains_key(agent);
    if updates.frozen || updates.row(agent).is_none() || (known && by != By::You) {
        return;
    }
    updates.wanted.insert(agent, by);
    if !known {
        cx.spawn(async move |cx| drive(agent, cx).await).detach();
    }
}

/// Every update fuxx may do by itself, once a check is done.
pub(super) fn update_by_itself(cx: &mut App) {
    if !fuxx_ui::platform::native_notify::is_bundled() || !schedule::switched_on(cx) {
        return;
    }
    let updates = cx.global::<AgentUpdates>();
    for agent in updates.due_by_itself(now_unix()) {
        update(agent, By::Itself, cx);
    }
}

/// Every update fuxx closed in the middle of, once a check is done.
pub(super) fn settle_begun(cx: &mut App) {
    let agents = fuxx_agent::providers::acp::updatable();
    for (agent, provider) in agents {
        let updates = cx.global_mut::<AgentUpdates>();
        let begun = updates.state.begun.get(agent).cloned();
        let (Some(begun), Some(says)) = (begun, provider.updates()) else {
            continue;
        };
        // This fuxx's own, still going.
        if updates.wanted.contains_key(agent) {
            continue;
        }
        if updates.row(agent).is_none() {
            // Half replaced, it may not be found at all.
            updates.add(AgentRow {
                agent,
                updates: says,
                now: None,
                owner: begun.owner,
                offer: Offer::UpToDate,
                offline: false,
                doing: Doing::Nothing,
                ended: None,
            });
        }
        update(agent, By::Begun, cx);
    }
}

/// `agent`'s update, from its turn to its end.
async fn drive(agent: &'static str, cx: &mut AsyncApp) {
    loop {
        let wait = match cx.update(|cx| begin(agent, cx)) {
            Step::Drop => return,
            Step::Wait => TURN_AGAIN,
            Step::Go => {
                let table = cx.background_executor().spawn(async { ps_table() }).await;
                let rest = |cx: &mut App| {
                    let tabs = agent_tabs_everywhere(cx);
                    all_rest(agent, &tabs, table.as_deref(), cx)
                };
                if cx.update(rest) {
                    run(agent, cx).await;
                    return;
                }
                TABS_AGAIN
            }
        };
        cx.background_executor().timer(wait).await;
    }
}

/// Its turn: from here its tabs hold what is sent.
fn begin(agent: &'static str, cx: &mut App) -> Step {
    let on = schedule::switched_on(cx);
    let updates = cx.global_mut::<AgentUpdates>();
    let by = updates.wanted.get(agent).copied();
    let step = next_step(by, on, updates.held.is_some());
    match step {
        Step::Drop => {
            updates.wanted.remove(agent);
            updates.now_doing(agent, Doing::Nothing);
        }
        Step::Wait => updates.now_doing(agent, Doing::Next),
        Step::Go => updates.held = updates.row(agent).map(|r| r.updates.program),
    }
    step
}

/// A scene's update of `agent` asks for its turn; false: it has to wait.
#[cfg(feature = "ui-shots")]
pub(crate) fn shot_begin(agent: &'static str, cx: &mut App) -> bool {
    let updates = cx.global_mut::<AgentUpdates>();
    updates.wanted.insert(agent, By::You);
    begin(agent, cx) == Step::Go
}

/// Puts the agent's `tabs` (of every agent's) to sleep when every one of them rests; else none, and lets go.
pub(crate) fn all_rest(
    agent: &'static str,
    tabs: &[Entity<AgentTab>],
    table: Option<&[Proc]>,
    cx: &mut App,
) -> bool {
    let program = cx.global::<AgentUpdates>().held;
    let its: Vec<_> = tabs
        .iter()
        .filter(|tab| tab.read(cx).program() == program)
        .map(|tab| (tab.read(cx).rests(table), tab))
        .collect();
    let busy = its.iter().filter(|(rest, _)| *rest == Rest::Busy).count();
    let doing = if busy > 0 {
        Doing::Waiting(busy)
    } else {
        Doing::Updating
    };
    cx.global_mut::<AgentUpdates>().now_doing(agent, doing);
    if busy > 0 {
        release(tabs, cx);
        return false;
    }
    for (rest, tab) in its {
        if rest == Rest::Quiet {
            tab.update(cx, |tab, cx| tab.fall_asleep(cx));
        }
    }
    true
}

/// What `agent`'s update runs with, the way it goes, and what is kept until it ends; None when nothing is offered any more.
pub(super) fn job(
    agent: &'static str,
    updates: &mut AgentUpdates,
) -> Option<(host::Real, bool, Begun)> {
    let left = updates.wanted.get(agent) == Some(&By::Begun);
    let begun = updates.state.begun.get(agent).filter(|_| left).cloned();
    let row = updates.row(agent)?;
    let kept = match (begun, row.offer) {
        (Some(begun), _) => begun,
        (None, Offer::Newer { .. } | Offer::UpdatesItself) if !left => Begun {
            from: row.now,
            to: row.newer(),
            owner: row.owner.clone(),
        },
        _ => return None,
    };
    let hands = host::Real::new(agent, row.updates, kept.owner.clone())?;
    Some((hands, left, kept))
}

/// The update itself, then what came of it.
async fn run(agent: &'static str, cx: &mut AsyncApp) {
    let job = cx.update(|cx| {
        let updates = cx.global_mut::<AgentUpdates>();
        let job = job(agent, updates)?;
        updates.state.begun.insert(agent.into(), job.2.clone());
        save(cx);
        Some(job)
    });
    let ended = match job {
        Some((hands, left, Begun { from, to, .. })) => {
            let work = async move {
                let hands = hands.found(crate::agent_catalog::login_path());
                let done = if left {
                    settle(&hands, from, to, hands.can_pin())
                } else {
                    carry_out(&hands, to, hands.can_pin())
                };
                (done, Some(hands.now()))
            };
            cx.background_executor().spawn(work).await
        }
        None => (Done::Same, None),
    };
    cx.update(|cx| {
        let (done, now) = ended;
        eprintln!("[fuxx] agent updates: {agent}: {done:?}");
        let changed = matches!(done, Done::Updated(_));
        let updates = cx.global_mut::<AgentUpdates>();
        // Nothing ran: its version is what the row says.
        let now = now.unwrap_or_else(|| updates.row(agent).and_then(|r| r.now));
        updates.ended(agent, done, now, now_unix());
        let program = updates.held.filter(|_| changed);
        save(cx);
        release(&agent_tabs_everywhere(cx), cx);
        if let Some(program) = program {
            read_again(Again::Program(program), cx);
        }
    });
}

/// The tabs' messages and starts go on.
pub(crate) fn release(tabs: &[Entity<AgentTab>], cx: &mut App) {
    let program = cx.global_mut::<AgentUpdates>().held.take();
    for tab in tabs {
        if tab.read(cx).program() == program {
            tab.update(cx, |tab, cx| tab.update_released(cx));
        }
    }
}
