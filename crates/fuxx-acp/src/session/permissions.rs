//! The agent's permission requests: shown as an ask, answered with the agent's own option of the kind you picked,
//! cancelled when you stop the turn. Owns: the open asks. Must not: decide for you (this client never answers on
//! its own; the app may, for its own tools).

use super::client::AcpClient;
use crate::error::AcpError;
use crate::event::{AcpEvent, Output, PermKind, PermOption, PermissionAsk, ToolCall};
use crate::ids::{RpcId, ToolCallId};
use crate::wire::Payload;
use crate::wire::rpc::Outgoing;
use crate::wire::types::{self, RequestPermission};

impl AcpClient {
    pub(super) fn on_permission(&mut self, id: RpcId, params: Payload, o: &mut Output) {
        let request = match params.read::<RequestPermission>() {
            Ok(request) => request,
            Err(e) => return o.lines.push(Outgoing::error(&id, &e)),
        };
        let options = request.options();
        let call_id = ToolCallId(request.tool_call.tool_call_id.clone());
        let mut call = self
            .tools
            .get(&call_id)
            .cloned()
            .unwrap_or_else(|| ToolCall::empty(call_id));
        request.tool_call.merge_into(&mut call);
        self.tools.insert(call.id.clone(), call.clone());
        self.asks.insert(id.clone(), options.clone());
        o.events.push(AcpEvent::Permission(PermissionAsk {
            ask: id,
            call,
            options,
        }));
    }

    /// Answers `ask` with its first option of the kinds in `prefer`, in order; none of them: cancelled.
    pub(super) fn answer(&mut self, ask: &RpcId, prefer: &[PermKind], o: &mut Output) {
        let Some(options) = self.asks.remove(ask) else {
            return;
        };
        let pick = prefer
            .iter()
            .find_map(|kind| options.iter().find(|opt| &opt.kind == kind));
        let outcome = types::permission_outcome(pick.map(|opt: &PermOption| opt.id.as_str()));
        o.lines.push(Outgoing::respond(ask, outcome));
    }

    /// Every ask still open is cancelled (the turn is being stopped).
    pub(super) fn cancel_asks(&mut self, o: &mut Output) {
        for (ask, _) in self.asks.drain() {
            o.lines
                .push(Outgoing::respond(&ask, types::permission_outcome(None)));
        }
    }

    /// An agent request fuxx doesn't serve: refused at once, so the agent never waits.
    pub(super) fn refuse(id: &RpcId, method: String, o: &mut Output) {
        o.lines
            .push(Outgoing::error(id, &AcpError::UnknownMethod(method)));
    }
}
