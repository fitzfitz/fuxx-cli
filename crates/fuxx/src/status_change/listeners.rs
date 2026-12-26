//! What each part of the app does when a status changes, in `bus`'s order. Each says itself what isn't news to it.
//! Must not: change the status, or tell another `StatusChanged`.

use fuxx_agent::presets::agent_for;
use fuxx_term::procs::{self, ProgramState};
use fuxx_wire::events::{Event, Subject};
use gpui::Context;

use super::StatusChanged;
use crate::agent_settings::PresetSettings;
use crate::notifier;
use crate::workspace::Workspace;
use fuxx_term::status::Status;

/// The tab's unseen-finish mark.
pub(super) fn finish(ws: &mut Workspace, e: &StatusChanged, _: &mut Context<Workspace>) {
    if let Some(tab) = e.tab.filter(|_| e.happened_now()) {
        ws.note_finish(tab, e.from, e.to, e.looking);
    }
}

/// The edit ledger's working span, so an edit seen meanwhile can be the agent's.
pub(super) fn ledger(ws: &mut Workspace, e: &StatusChanged, cx: &mut Context<Workspace>) {
    let Some(on) = e.work_turned() else {
        return;
    };
    match (e.who, e.tab) {
        (Subject::Terminal(id), _) => ws.ledger_terminal_working(id, on, cx),
        (Subject::Agent(_), Some(tab)) => ws.ledger_agent_working(tab, on, cx),
        (Subject::Agent(_), None) => {}
    }
}

/// The Activity entry.
pub(super) fn activity(ws: &mut Workspace, e: &StatusChanged, _: &mut Context<Workspace>) {
    if !e.happened_now() {
        return;
    }
    let log = match e.who {
        Subject::Terminal(id) => ws
            .index_of(id)
            .and_then(|at| ws.sessions.get_mut(at))
            .map(|s| &mut s.activity),
        Subject::Agent(_) => e
            .tab
            .and_then(|tab| ws.agents.slot_mut(tab))
            .map(|slot| &mut slot.activity),
    };
    if let Some(log) = log {
        log.status(e.to, e.lasted, e.question.clone(), fuxx_base::clock::now());
    }
}

/// The `status.changed` event: every change, history too.
pub(super) fn scripts(ws: &mut Workspace, e: &StatusChanged, _: &mut Context<Workspace>) {
    let (from, to) = (e.from, e.to);
    ws.emit_about(&Event::StatusChanged { from, to }, e.who, e.tab);
}

/// The notification, worded by `notifier::words`: about the command that `ended`, else under the name of the one still
/// running there, if any.
pub(super) fn notice(ws: &mut Workspace, e: &StatusChanged, cx: &mut Context<Workspace>) {
    if !e.worth_a_notice() {
        return;
    }
    let Some(noticed) = ws.noticed(e.who, e.tab) else {
        return;
    };
    let (doing, running) = ws.doing_and_running(e.who, e.tab);
    // Not when it is what the workspace is called already (an unnamed, untitled one): `pnpm dev — Finished`, not
    // `pnpm dev — pnpm dev`.
    let name = ws.notice_name(&noticed);
    let running = running.filter(|r| *r != name);
    let Some(words) = notifier::words(
        e.to,
        e.question.as_deref(),
        e.worked,
        doing.as_deref(),
        running.as_deref(),
        e.ended.as_ref(),
    ) else {
        return;
    };
    // A short run (an agent's pause) is in the 🔔 list but makes no banner; a command's ending always does.
    let banner = words.always || notifier::worth_a_banner(e.to, e.worked);
    ws.tell_notice(&noticed, e.to, &words, banner, cx);
    if let Subject::Terminal(id) = e.who
        && let Some(session) = ws.index_of(id).and_then(|at| ws.sessions.get_mut(at))
    {
        session.done_bannered = banner && e.to == Status::Done;
        session.end_told = e.ended.is_some();
    }
}

impl Workspace {
    /// Terminal `id` started or stopped working, when what it runs is an agent: a known one, or one of the presets (as
    /// `note_agents`). A plain shell running a build never reports.
    fn ledger_terminal_working(&mut self, id: u64, on: bool, cx: &mut Context<Self>) {
        if !on {
            // An open span ends; with none open, nothing happens.
            crate::edit_ledger_global::update(cx, |l, now| l.end_working(id, now));
            return;
        }
        let ProgramState::Running(program) = self.programs.state(id) else {
            return;
        };
        let is_agent = procs::is_known_agent(&program)
            || agent_for(&program, &cx.global::<PresetSettings>().presets).is_some();
        if !is_agent {
            return;
        }
        let Some(ws) = self.index_of(id).and_then(|at| self.workspace_of(at)) else {
            return;
        };
        let mark = crate::edit_ledger_global::agent_mark_for(&program);
        crate::edit_ledger_global::update(cx, |l, now| l.working(ws, mark, id, true, now));
    }

    /// What it is doing (its title) and the command running there, for the notification's words.
    fn doing_and_running(
        &self,
        who: Subject,
        tab: Option<fuxx_workspace::model::TabId>,
    ) -> (Option<String>, Option<String>) {
        match who {
            Subject::Terminal(id) => {
                let session = self.index_of(id).map(|at| &self.sessions.items()[at]);
                session.map_or((None, None), |s| {
                    let text = |t: &gpui::SharedString| t.to_string();
                    (s.title.as_ref().map(text), s.command.as_ref().map(text))
                })
            }
            Subject::Agent(_) => (tab.and_then(|tab| self.agent_doing(tab)), None),
        }
    }
}
