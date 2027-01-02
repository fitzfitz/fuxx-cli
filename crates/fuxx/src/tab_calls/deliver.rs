//! What moves the calls on: a tab opening or closing, a new call, and what the tabs tell (`calls_after`). A waiting call
//! goes to its tab when that tab is free, and ends with the turn it began. Must not: run on a timer, or give a tab a
//! call in the middle of its turn.

use std::path::PathBuf;

use fuxx_calls::calls::{AskId, Finished, Withdrawn};
use fuxx_calls::names::Saved;
use fuxx_calls::words::{self, Ending};
use fuxx_term::status::Status;
use fuxx_workspace::model::TabId;
use gpui::{Context, Entity};

use crate::agent_tab::tab_item::AgentData;
use crate::agent_tab::{AgentTab, AgentTabEvent, WaitingCall};
use crate::workspace::Workspace;

impl Workspace {
    /// Agent tab `tab` is here: its handle (saved, or from the chat it comes back with), and the tools its agent starts
    /// with, when it can take them.
    pub(crate) fn join_calls(
        &mut self,
        tab: TabId,
        view: &Entity<AgentTab>,
        cx: &mut Context<Self>,
    ) {
        let Some(data) = self.model.data_of::<AgentData>(tab) else {
            return;
        };
        let provider = fuxx_agent::providers::by_name(&data.provider);
        let agent = provider.map_or(data.provider.as_str(), |p| p.info().name);
        let agent = fuxx_calls::handle::clean(agent).unwrap_or_else(|| "agent".into());
        // From before handles: its title, which is its first message's.
        let first = || fuxx_calls::handle::from_message(data.title.as_deref()?);
        let saved = Saved {
            auto: data.handle.clone().or_else(first),
            yours: data.renamed.clone(),
        };
        self.calls.names.add(tab, &agent, saved);
        view.update(cx, |view, _| view.set_own_tab(tab));
        cx.observe_release(view, move |this, _, cx| this.calls_tab_closed(tab, cx))
            .detach();
        let Some(wait) = provider.and_then(|p| p.tool_wait()) else {
            return;
        };
        let Some(secret) = self.calls.new_secret(tab) else {
            return;
        };
        let socket = self.scripting.tab_socket().map(PathBuf::from);
        if let (Some(socket), Ok(program)) = (socket, std::env::current_exe()) {
            let server = crate::tab_tools::tool_server(
                &program,
                &socket,
                &secret,
                wait,
                crate::browser_host::tools_in_agent_tabs(cx),
            );
            view.update(cx, |view, _| view.set_tool_server(server));
        }
    }

    /// What agent tab `tab` told the Workspace, for the calls it runs, makes or could take.
    pub(crate) fn calls_after(
        &mut self,
        tab: TabId,
        event: &AgentTabEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            AgentTabEvent::Title(_) => self.name_tab(tab, cx),
            AgentTabEvent::Status {
                status: status @ (Status::Working | Status::Waiting),
                ..
            } => {
                self.browser_agent_is(tab, *status, cx);
                self.calls.calls.turn_began(tab);
                self.name_tab(tab, cx);
            }
            AgentTabEvent::Status { .. } => {
                self.call_turn_ended(tab, cx);
                self.deliver(tab, cx);
            }
            AgentTabEvent::TurnEnded => {
                self.call_turn_ended(tab, cx);
                self.calls.calls.caller_turn_ended(tab);
                self.deliver(tab, cx);
            }
            AgentTabEvent::Stopped { over } => {
                self.withdraw_calls(tab, cx);
                self.browser_turn_ended(tab, cx);
                if *over {
                    self.call_turn_ended(tab, cx);
                    self.deliver(tab, cx);
                }
            }
            AgentTabEvent::Failed(why) => {
                self.withdraw_calls(tab, cx);
                let done = self.calls.calls.gave_up(tab);
                self.finish_call(done, &Ending::Failed(why.clone()));
                self.browser_turn_ended(tab, cx);
                self.deliver(tab, cx);
            }
            AgentTabEvent::CallEnded(ending) => {
                let done = self.calls.calls.gave_up(tab);
                self.finish_call(done, ending);
                self.deliver(tab, cx);
            }
            AgentTabEvent::Freed => self.deliver(tab, cx),
            AgentTabEvent::ChatIn => self.answer_reads(tab, cx),
            AgentTabEvent::CallDismissed(id) => {
                let done = self.calls.calls.dismiss(*id);
                self.finish_call(done, &Ending::TurnedDown);
                self.show_waiting(tab, cx);
            }
            _ => {}
        }
        if let AgentTabEvent::Title(_)
        | AgentTabEvent::Status { .. }
        | AgentTabEvent::Asleep(_)
        | AgentTabEvent::AtOpened = event
        {
            self.tell_open_tabs(cx);
        }
    }

    /// The next call waiting for `tab` goes to it, if it is free.
    pub(super) fn deliver(&mut self, tab: TabId, cx: &mut Context<Self>) {
        let view = self.agents.slot(tab).map(|slot| slot.view.clone());
        if let Some(view) = view.filter(|view| view.read(cx).free_for_call())
            && let Some((id, message)) = self.next_call(tab)
        {
            self.calls.calls.delivered(id);
            view.update(cx, |view, cx| view.take_call(message, cx));
        }
        self.show_waiting(tab, cx);
    }

    /// The call to give `tab` now, worded with its caller's name. One whose caller hung up is dropped on the way.
    fn next_call(&mut self, tab: TabId) -> Option<(AskId, String)> {
        loop {
            let id = self.calls.calls.next(tab)?;
            if (self.calls.waiters.get(&id)).is_some_and(|w| w.conn.peer_gone()) {
                self.calls.waiters.remove(&id);
                self.calls.calls.dismiss(id);
                continue;
            }
            let ask = self.calls.calls.get(id)?;
            let agent = self.agents.slot(ask.caller).map(|slot| slot.label.clone());
            let from = self.calls.name(ask.caller);
            return Some((
                id,
                words::mark(&from, agent.as_deref().unwrap_or("agent"), &ask.message),
            ));
        }
    }

    /// `tab`'s turn ended: the call it ran, if it ran one, is answered.
    fn call_turn_ended(&mut self, tab: TabId, cx: &mut Context<Self>) {
        // A subagent of its may still work, on a page too: its tab then says so.
        let slot = self.agents.slot(tab);
        let status = slot.map(|slot| slot.view.read(cx).shown_status());
        if !matches!(status, Some(Status::Working | Status::Waiting)) {
            self.browser_turn_ended(tab, cx);
        }
        let Some(done) = self.calls.calls.ended(tab) else {
            return;
        };
        if let Some(slot) = self.agents.slot(tab) {
            let ending = slot.view.read(cx).call_ending();
            self.finish_call(Some(done), &ending);
        }
    }

    fn finish_call(&mut self, done: Option<Finished<TabId>>, ending: &Ending) {
        if let Some(done) = done {
            self.calls.answer(done.id, ending);
        }
    }

    /// `id`'s caller can wait no longer; the call goes on.
    pub(super) fn call_waited_out(&mut self, id: AskId) {
        if let Some(at) = self.calls.calls.timed_out(id) {
            self.calls.answer(id, &Ending::StillWorking(at));
        }
    }

    /// `caller` was stopped, or is gone: what it asked goes, waiting or running.
    fn withdraw_calls(&mut self, caller: TabId, cx: &mut Context<Self>) {
        let gone = self.calls.calls.withdraw(caller);
        self.drop_withdrawn(gone, cx);
    }

    fn drop_withdrawn(&mut self, gone: Withdrawn<TabId>, cx: &mut Context<Self>) {
        // Its tool may still wait: never left hanging.
        let stopped = Ending::Stopped(None);
        for (id, tab) in &gone.running {
            self.calls.answer(*id, &stopped);
            if let Some(view) = self.agents.slot(*tab).map(|slot| slot.view.clone()) {
                view.update(cx, |view, cx| view.stop_call(cx));
            }
        }
        for (id, tab) in &gone.queued {
            self.calls.answer(*id, &stopped);
            self.show_waiting(*tab, cx);
        }
    }

    /// Agent tab `tab` closed, however it did: its callers hear it, its own calls go, its handle is free.
    fn calls_tab_closed(&mut self, tab: TabId, cx: &mut Context<Self>) {
        self.browser_turn_ended(tab, cx);
        let gone = self.calls.calls.close(tab);
        for done in gone.asked {
            self.finish_call(Some(done), &Ending::Closed);
        }
        self.drop_withdrawn(gone.withdrawn, cx);
        self.calls.reads.close(tab);
        self.calls.names.close(tab);
        self.calls.secrets.retain(|_, t| *t != tab);
        self.tell_pills(tab, cx);
    }

    /// The calls waiting for `tab`, shown under its chat.
    pub(super) fn show_waiting(&self, tab: TabId, cx: &mut Context<Self>) {
        let Some(slot) = self.agents.slot(tab) else {
            return;
        };
        let waiting: Vec<WaitingCall> = (self.calls.calls.queued(tab))
            .map(|ask| WaitingCall {
                id: ask.id,
                from: self.calls.name(ask.caller),
                message: ask.message.clone(),
            })
            .collect();
        if slot.view.read(cx).waiting_calls() != waiting {
            slot.view
                .update(cx, |view, cx| view.set_waiting_calls(waiting, cx));
        }
    }
}
