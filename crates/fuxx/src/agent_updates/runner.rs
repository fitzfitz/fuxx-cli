//! One update from the app's side: hold what is sent to the agent's tabs, put them to sleep (all of them, or none while one
//! works), update off the UI thread, let go. One at a time; an update that has to wait looks again each minute.

use super::model::{Step, next_step};
use super::news::{Again, read_again};
use super::{AgentUpdates, Doing, host, save, schedule};
use crate::agent_tab::Rest;
use crate::workspace_agent::agent_tabs_everywhere;
use fuxx_agent::updates::{Done, Offer, carry_out};
use fuxx_base::clock::now_unix;
use fuxx_term::procs::{Proc, ps_table};
use gpui::{App, AsyncApp};
use std::time::Duration;

/// Who asked for an update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// The button.
    You,
    /// fuxx, by itself.
    Itself,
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
    if updates.frozen || updates.row(agent).is_none() || (known && by == By::Itself) {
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

/// `agent`'s update, from its turn to its end.
async fn drive(agent: &'static str, cx: &mut AsyncApp) {
    loop {
        let wait = match cx.update(|cx| begin(agent, cx)) {
            Step::Drop => return,
            Step::Wait => TURN_AGAIN,
            Step::Go => {
                let table = cx.background_executor().spawn(async { ps_table() }).await;
                if cx.update(|cx| all_rest(agent, table.as_deref(), cx)) {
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

/// Puts the agent's tabs to sleep when every one of them rests; else none, and lets go.
fn all_rest(agent: &'static str, table: Option<&[Proc]>, cx: &mut App) -> bool {
    let program = cx.global::<AgentUpdates>().held;
    let tabs: Vec<_> = agent_tabs_everywhere(cx)
        .into_iter()
        .filter(|tab| tab.read(cx).program() == program)
        .map(|tab| (tab.read(cx).rests(table), tab))
        .collect();
    let busy = tabs.iter().filter(|(rest, _)| *rest == Rest::Busy).count();
    let doing = if busy > 0 {
        Doing::Waiting(busy)
    } else {
        Doing::Updating
    };
    cx.global_mut::<AgentUpdates>().now_doing(agent, doing);
    if busy > 0 {
        release(cx);
        return false;
    }
    for (rest, tab) in tabs {
        if rest == Rest::Quiet {
            tab.update(cx, |tab, cx| tab.fall_asleep(cx));
        }
    }
    true
}

/// The update itself, then what came of it.
async fn run(agent: &'static str, cx: &mut AsyncApp) {
    let job = cx.update(|cx| {
        let row = cx.global_mut::<AgentUpdates>().row(agent)?;
        let to = match row.offer {
            Offer::Newer { to, .. } => Some(to),
            _ => None,
        };
        Some((host::Real::new(agent, row.updates, row.owner.clone())?, to))
    });
    let done = match job {
        Some((hands, to)) => {
            let work = async move {
                let hands = hands.found(crate::agent_catalog::login_path());
                carry_out(&hands, to, hands.can_pin())
            };
            cx.background_executor().spawn(work).await
        }
        None => Done::Same,
    };
    cx.update(|cx| {
        eprintln!("[fuxx] agent updates: {agent}: {done:?}");
        let changed = matches!(done, Done::Updated(_));
        let updates = cx.global_mut::<AgentUpdates>();
        updates.ended(agent, done, now_unix());
        let program = updates.held.filter(|_| changed);
        save(cx);
        release(cx);
        if let Some(program) = program {
            read_again(Again::Program(program), cx);
        }
    });
}

/// The tabs' messages and starts go on.
fn release(cx: &mut App) {
    let program = cx.global_mut::<AgentUpdates>().held.take();
    for tab in agent_tabs_everywhere(cx) {
        if tab.read(cx).program() == program {
            tab.update(cx, |tab, cx| tab.update_released(cx));
        }
    }
}
