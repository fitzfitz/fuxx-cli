//! Applying `session/update`s: the conversation (replies, thinking, your replayed messages), tool calls as they fill
//! in, the plan, the menus (modes, options, `/` commands), usage and suggestions. Owns: nothing of its own; it
//! updates the client's tool calls and catalog. Must not: write lines (updates need no answer).

use super::client::AcpClient;
use super::lifecycle::Phase;
use super::turn::Messages;
use crate::event::{AcpEvent, Output, StopReason, ToolCall};
use crate::ids::{SessionId, ToolCallId};
use crate::wire::Payload;
use crate::wire::updates::{SessionNotification, SessionUpdate, ToolStatus, WireToolCall};

impl AcpClient {
    /// A plan: the older `plan` is the list whole; of the plan operations, only the session's checklist is
    /// (`AcpProfile::checklist_plan`), a removed one an empty list.
    fn on_plan(&self, update: SessionUpdate, events: &mut Vec<AcpEvent>) {
        let list = match update {
            SessionUpdate::Plan { entries } => {
                Some(entries.into_iter().map(|e| e.into_entry()).collect())
            }
            SessionUpdate::PlanUpdate { plan } if self.profile().checklist_plan(&plan.plan_id) => {
                plan.into_entries()
            }
            SessionUpdate::PlanRemoved { plan_id } if self.profile().checklist_plan(&plan_id) => {
                Some(Vec::new())
            }
            _ => None,
        };
        events.extend(list.map(AcpEvent::Plan));
    }

    pub(super) fn on_update(&mut self, params: Payload, o: &mut Output) {
        let Ok(note) = params.read::<SessionNotification>() else {
            return;
        };
        if note
            .session_id
            .as_ref()
            .is_some_and(|s| self.leaving.closed(s))
        {
            return;
        }
        let events = &mut o.events;
        // A subagent's own updates name its session (C1): they stay in its lane.
        if let Some(lane) = note.session_id.filter(|s| !self.is_main(s)) {
            return self.on_lane_update(lane, note.update, events);
        }
        if self.turn.is_none()
            && matches!(
                note.update,
                SessionUpdate::AgentMessageChunk(_)
                    | SessionUpdate::AgentThoughtChunk(_)
                    | SessionUpdate::ToolCall(_)
                    | SessionUpdate::ToolCallUpdate(_)
            )
        {
            self.own_turn = true;
        }
        match note.update {
            SessionUpdate::AgentMessageChunk(chunk) => {
                if let Some(text) = chunk.content.text() {
                    self.messages.reply_chunk(chunk.message_id, text, events);
                }
            }
            SessionUpdate::AgentThoughtChunk(chunk) => {
                if let Some(text) = chunk.content.text() {
                    self.messages.thought_chunk(text, events);
                }
            }
            SessionUpdate::UserMessageChunk(chunk) => {
                self.messages.close(events);
                if let Some(text) = chunk.content.text() {
                    events.push(AcpEvent::PastUser(text.to_string()));
                }
            }
            SessionUpdate::ToolCall(wire) => self.tool(wire, true, None, events),
            SessionUpdate::ToolCallUpdate(wire) => self.tool(wire, false, None, events),
            update @ (SessionUpdate::Plan { .. }
            | SessionUpdate::PlanUpdate { .. }
            | SessionUpdate::PlanRemoved { .. }) => self.on_plan(update, events),
            SessionUpdate::CurrentModeUpdate { current_mode_id } => {
                self.catalog.current_mode = Some(current_mode_id.clone());
                events.push(AcpEvent::Mode(current_mode_id));
            }
            SessionUpdate::AvailableCommandsUpdate { available_commands } => {
                self.catalog.commands = available_commands
                    .into_iter()
                    .map(|c| crate::event::CommandInfo {
                        name: c.name,
                        description: c.description,
                    })
                    .collect();
                events.push(AcpEvent::Catalog(self.catalog.clone()));
            }
            SessionUpdate::ConfigOptionUpdate { config_options } => {
                self.catalog.options = config_options
                    .into_iter()
                    .map(|o| o.into_option())
                    .collect();
                self.keep_models();
                events.push(AcpEvent::Catalog(self.catalog.clone()));
            }
            SessionUpdate::UsageUpdate {
                used,
                size,
                cost,
                meta,
            } => {
                events.push(AcpEvent::Usage {
                    used,
                    size,
                    cost: cost.map(|c| c.into_cost()),
                });
                let windows = self.profile().rate_limits(meta.as_ref());
                events.extend(windows.into_iter().map(AcpEvent::RateLimit));
                // The usage a turn the agent started by itself ends with (`claude-agent-acp` sends it at the turn's
                // `result`): no prompt response will come for it.
                if self.turn.is_none() && std::mem::take(&mut self.own_turn) {
                    self.messages.close(events);
                    events.push(AcpEvent::TurnDone {
                        stop: StopReason::EndTurn,
                    });
                }
            }
            SessionUpdate::PromptSuggestionsUpdate { suggestions } => {
                if let Some(first) = suggestions.first().filter(|_| self.opts.prompt_suggestions) {
                    events.push(AcpEvent::Suggestion(first.text()));
                }
            }
            SessionUpdate::SubagentUpdate(wire) => self.on_subagent(wire, events),
            SessionUpdate::SessionMessage(wire) => self.on_session_message(wire, events),
            SessionUpdate::CompactionUpdate(wire) => events.extend(wire.into_event()),
            SessionUpdate::Other => {}
        }
    }

    /// A tool call (`start`) or an update to one: the reply before a new call is done; an update reports the call as
    /// it now stands (also the one that ends it, so its final content is seen), then an end says so.
    fn tool(
        &mut self,
        wire: WireToolCall,
        start: bool,
        lane: Option<SessionId>,
        events: &mut Vec<AcpEvent>,
    ) {
        let id = ToolCallId(wire.tool_call_id.clone());
        if start {
            self.messages.close(events);
        }
        let parent = self.tool_lane(&wire, events).or(lane);
        let failed = wire
            .raw_output()
            .is_some_and(|out| self.profile().call_failed(out));
        let call = self
            .tools
            .entry(id.clone())
            .or_insert_with(|| ToolCall::empty(id.clone()));
        let status = wire.merge_into(call);
        if parent.is_some() {
            call.parent = parent;
        }
        if start {
            events.push(AcpEvent::ToolStarted(call.clone()));
        }
        let merged = call.clone();
        match status {
            ToolStatus::Completed | ToolStatus::Failed => {
                if !start {
                    events.push(AcpEvent::ToolUpdated(call.clone()));
                }
                let output = call.text();
                // A finished call is forgotten: its content (whole files, for an edit) isn't kept for the session.
                self.tools.remove(&id);
                events.push(AcpEvent::ToolFinished {
                    id,
                    ok: status == ToolStatus::Completed && !failed,
                    output,
                });
            }
            ToolStatus::Running if !start => events.push(AcpEvent::ToolUpdated(call.clone())),
            ToolStatus::Running => {}
        }
        self.call_extras(&merged, status, events);
    }

    /// Whether `session` is the main agent's (before the session opens, every update is: subagents run in turns).
    fn is_main(&self, session: &SessionId) -> bool {
        match &self.phase {
            Phase::Ready(main) => main == session,
            _ => true,
        }
    }

    /// An update of subagent `lane`'s own session: its words and its calls in its lane; its menus, usage, mode and
    /// plan are not the tab's.
    fn on_lane_update(
        &mut self,
        lane: SessionId,
        update: SessionUpdate,
        events: &mut Vec<AcpEvent>,
    ) {
        match update {
            SessionUpdate::AgentMessageChunk(chunk) => {
                if let Some(text) = chunk.content.text() {
                    let messages = self
                        .lane_messages
                        .entry(lane.clone())
                        .or_insert_with(|| Messages::of_lane(lane));
                    messages.reply_chunk(chunk.message_id, text, events);
                }
            }
            SessionUpdate::ToolCall(wire) => self.tool(wire, true, Some(lane), events),
            SessionUpdate::ToolCallUpdate(wire) => self.tool(wire, false, Some(lane), events),
            SessionUpdate::SubagentUpdate(wire) => self.on_subagent(wire, events),
            SessionUpdate::SessionMessage(wire) => self.on_session_message(wire, events),
            _ => {}
        }
    }
}
