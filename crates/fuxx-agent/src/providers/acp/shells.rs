//! Background shells on the native path (M11bj): `fuxx_acp`'s shell events as fuxx's (a relative log under the
//! agent's own folder), and the agent's own shell reader (`ShellSignals`, Claude's) fed the calls, its forwarded
//! messages and the results. Owns: nothing of its own. Must not: name an agent.

use super::adapter::AcpTranslator;
use crate::providers::{Event, ShellEnd};
use fuxx_acp::{AcpEvent, ToolCall};
use serde_json::Value;

impl AcpTranslator {
    /// A shell event of `fuxx_acp`'s, or a message for the agent's reader.
    pub(super) fn shell_event(&mut self, event: AcpEvent) -> Vec<Event> {
        match event {
            AcpEvent::ShellStarted {
                id,
                call,
                description,
                command,
                output,
                stop,
                pid,
            } => vec![Event::ShellStarted {
                id,
                call: call.0,
                description,
                command,
                output: output.map(|o| match &self.agent_home {
                    Some(home) if o.is_relative() => home.join(o),
                    _ => o,
                }),
                stop,
                pid,
                since: None,
            }],
            AcpEvent::ShellEnded { id, end } => vec![Event::ShellEnded {
                id,
                end: match end {
                    fuxx_acp::ShellEnd::Done => ShellEnd::Done,
                    fuxx_acp::ShellEnd::Failed => ShellEnd::Failed,
                    fuxx_acp::ShellEnd::Stopped => ShellEnd::Stopped,
                },
                output: None,
            }],
            AcpEvent::ShellLine { id, line } => vec![Event::ShellLine { id, line }],
            AcpEvent::AgentSignal { message } => {
                let (Some(signals), Ok(message)) = (
                    self.signals.as_mut(),
                    serde_json::from_str::<Value>(&message),
                ) else {
                    return Vec::new();
                };
                signals.signal(&message)
            }
            _ => Vec::new(),
        }
    }

    /// A call started or filled in: the agent's reader sees its input.
    pub(super) fn signals_call(&mut self, call: &ToolCall) {
        let (Some(signals), Some(input)) = (
            self.signals.as_mut(),
            call.raw_input
                .as_deref()
                .and_then(|t| serde_json::from_str::<Value>(t).ok()),
        ) else {
            return;
        };
        signals.call(&call.id.0, &input);
    }

    /// A call's result: what the agent's reader makes of it (a shell it started, told).
    pub(super) fn signals_result(&mut self, id: &str, output: Option<&str>) -> Option<Event> {
        self.signals.as_mut()?.result(id, output?)
    }
}
