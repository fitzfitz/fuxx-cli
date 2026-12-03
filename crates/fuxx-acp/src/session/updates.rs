//! Applying `session/update`s: the conversation (replies, thinking, your replayed messages), tool calls as they fill
//! in, the plan, the menus (modes, options, `/` commands), usage and suggestions. Owns: nothing of its own; it
//! updates the client's tool calls and catalog. Must not: write lines (updates need no answer).

use super::client::AcpClient;
use crate::event::{AcpEvent, Output, ToolCall};
use crate::ids::ToolCallId;
use crate::wire::types;
use crate::wire::updates::{SessionNotification, SessionUpdate, ToolStatus, WireToolCall};
use serde_json::Value;

impl AcpClient {
    pub(super) fn on_update(&mut self, params: Value, o: &mut Output) {
        let Ok(note) = types::read::<SessionNotification>(params) else {
            return;
        };
        let events = &mut o.events;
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
            SessionUpdate::ToolCall(wire) => self.tool(wire, true, events),
            SessionUpdate::ToolCallUpdate(wire) => self.tool(wire, false, events),
            SessionUpdate::Plan { entries } => {
                events.push(AcpEvent::Plan(
                    entries.into_iter().map(|e| e.into_entry()).collect(),
                ));
            }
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
            }
            SessionUpdate::PromptSuggestionsUpdate { suggestions } => {
                if let Some(first) = suggestions.first() {
                    events.push(AcpEvent::Suggestion(first.text()));
                }
            }
            SessionUpdate::SubagentUpdate(wire) => self.on_subagent(wire, events),
            SessionUpdate::SessionMessage(wire) => self.on_session_message(wire, events),
            SessionUpdate::Other => {}
        }
    }

    /// A tool call (`start`) or an update to one: the reply before a new call is done; an update reports the call as
    /// it now stands (also the one that ends it, so its final content is seen), then an end says so.
    fn tool(&mut self, wire: WireToolCall, start: bool, events: &mut Vec<AcpEvent>) {
        let id = ToolCallId(wire.tool_call_id.clone());
        if start {
            self.messages.close(events);
        }
        let parent = self.tool_lane(&wire, events);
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
        match status {
            ToolStatus::Completed | ToolStatus::Failed => {
                if !start {
                    events.push(AcpEvent::ToolUpdated(call.clone()));
                }
                let output = call.text();
                events.push(AcpEvent::ToolFinished {
                    id,
                    ok: status == ToolStatus::Completed,
                    output,
                });
            }
            ToolStatus::Running if !start => events.push(AcpEvent::ToolUpdated(call.clone())),
            ToolStatus::Running => {}
        }
    }
}
