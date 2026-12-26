//! Codex's asks: approvals (commands, file changes) and questions (`item/tool/requestUserInput`), each a request fuxx
//! answers later, as are a tool server's tools (`tool_asks`); anything else it asks is refused. Owns: `Ask`, turning asks into events and actions into answers.
//! Must not: run turns.

use super::{CodexClient, items, tool_asks};
use crate::rpc::Outgoing;
use fuxx_acp::{
    AcpAction, AcpError, AcpEvent, FormOption, FormQuestion, Output, PermKind, PermOption,
    PermissionAsk, QuestionAsk, RpcId, ToolCall, ToolCallId, ToolKind,
};
use serde_json::{Value, json};
use std::collections::HashMap;

/// An ask waiting for your answer.
pub(super) enum Ask {
    /// Each offered decision: its kind, and the value sent back.
    Approval(Vec<(PermKind, Value)>),
    /// The same for a tool server's tool: each value is the whole answer.
    Tool(Vec<(PermKind, Value)>),
    Question,
}

/// The decisions Codex offers when it doesn't list them.
fn default_decisions() -> Vec<Value> {
    ["accept", "acceptForSession", "decline", "cancel"]
        .into_iter()
        .map(Value::from)
        .collect()
}

/// One decision as an option: its id, words and kind.
fn option(decision: &Value) -> Option<PermOption> {
    let (id, name, kind) = match decision {
        Value::String(s) => match s.as_str() {
            "accept" => (s.clone(), "Allow".to_string(), PermKind::AllowOnce),
            "acceptForSession" => (
                s.clone(),
                "Allow for this session".to_string(),
                PermKind::AllowAlways,
            ),
            "decline" => (s.clone(), "Decline".to_string(), PermKind::RejectOnce),
            "cancel" => (
                s.clone(),
                "Decline and stop".to_string(),
                PermKind::RejectOnce,
            ),
            _ => return None,
        },
        Value::Object(m) => {
            let (key, inner) = m.iter().next()?;
            let words: Vec<&str> = inner
                .get("execpolicy_amendment")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let name = match words.is_empty() {
                true => "Always allow".to_string(),
                false => format!("Always allow `{}`", short_command(&words.join(" "))),
            };
            (key.clone(), name, PermKind::AllowAlways)
        }
        _ => return None,
    };
    Some(PermOption { id, name, kind })
}

impl CodexClient {
    /// Codex asks fuxx for something.
    pub(super) fn asked(&mut self, id: RpcId, method: &str, params: &Value, o: &mut Output) {
        match method {
            "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
                self.approval(id, method, params, o);
            }
            "item/tool/requestUserInput" => {
                let ask = question(id.clone(), params);
                self.asks.insert(id, Ask::Question);
                o.events.push(AcpEvent::Question(ask));
            }
            "mcpServer/elicitation/request" => match tool_asks::ask(&id, params, &self.tools) {
                Some((permission, ask)) => {
                    self.asks.insert(id, ask);
                    o.events.push(AcpEvent::Permission(permission));
                }
                // A form or a link of the server's own: fuxx has no card for it.
                None => o
                    .lines
                    .push(Outgoing::respond(&id, json!({"action": "decline"}))),
            },
            _ => o.lines.push(Outgoing::error(
                &id,
                &AcpError::UnknownMethod(method.to_string()),
            )),
        }
    }

    fn approval(&mut self, id: RpcId, method: &str, params: &Value, o: &mut Output) {
        let item = params["itemId"].as_str().unwrap_or_default().to_string();
        let call = match self.tools.get(&item) {
            Some(call) => call.clone(),
            None if method.starts_with("item/fileChange") => ToolCall {
                title: "Edit files".into(),
                kind: ToolKind::Edit,
                ..items::empty_call(&item)
            },
            None => items::command_call(&item, params),
        };
        let decisions = params["availableDecisions"]
            .as_array()
            .cloned()
            .unwrap_or_else(default_decisions);
        let offered: Vec<(PermOption, Value)> = decisions
            .iter()
            .filter_map(|d| option(d).map(|opt| (opt, d.clone())))
            .collect();
        self.asks.insert(
            id.clone(),
            Ask::Approval(
                offered
                    .iter()
                    .map(|(opt, d)| (opt.kind.clone(), d.clone()))
                    .collect(),
            ),
        );
        o.events.push(AcpEvent::Permission(PermissionAsk {
            ask: id,
            call,
            options: offered.into_iter().map(|(opt, _)| opt).collect(),
        }));
    }
}

/// A question request as a form.
fn question(id: RpcId, params: &Value) -> QuestionAsk {
    let text = |v: &Value, k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let questions = params["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|q| {
            let key = text(q, "id");
            FormQuestion {
                title: text(q, "question"),
                description: q.get("header").and_then(Value::as_str).map(String::from),
                options: q["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|opt| FormOption {
                        value: text(opt, "label"),
                        label: text(opt, "label"),
                        description: opt
                            .get("description")
                            .and_then(Value::as_str)
                            .map(String::from),
                    })
                    .collect(),
                multi: false,
                other_key: (q["isOther"] == true).then(|| format!("{key}:other")),
                key,
            }
        })
        .collect();
    QuestionAsk {
        ask: id,
        call: params["itemId"].as_str().map(|s| ToolCallId(s.into())),
        message: String::new(),
        questions,
    }
}

/// Your answer to an ask.
pub(super) fn answer(asks: &mut HashMap<RpcId, Ask>, action: AcpAction, o: &mut Output) {
    let (ask, result) = match action {
        AcpAction::Allow { ask } => decide(asks, ask, &[PermKind::AllowOnce]),
        AcpAction::AlwaysAllow { ask } => {
            decide(asks, ask, &[PermKind::AllowAlways, PermKind::AllowOnce])
        }
        AcpAction::Deny { ask } => decide(asks, ask, &[PermKind::RejectOnce]),
        AcpAction::Answer { ask, answers } => {
            let mut map = serde_json::Map::new();
            for a in answers {
                let mut words = a.picked;
                words.extend(a.other.filter(|w| !w.trim().is_empty()));
                map.insert(a.key, json!({"answers": words}));
            }
            (ask, Some(json!({"answers": map})))
        }
        AcpAction::Skip { ask } => (ask, Some(json!({"answers": {}}))),
        _ => return,
    };
    if let Some(result) = result
        && asks.remove(&ask).is_some()
    {
        o.lines.push(Outgoing::respond(&ask, result));
    }
}

/// The first offered decision of the first kind in `kinds` (Deny: `decline` before `cancel`, as listed).
fn decide(asks: &HashMap<RpcId, Ask>, ask: RpcId, kinds: &[PermKind]) -> (RpcId, Option<Value>) {
    let (offered, whole) = match asks.get(&ask) {
        Some(Ask::Approval(offered)) => (offered, false),
        Some(Ask::Tool(offered)) => (offered, true),
        Some(Ask::Question) | None => return (ask, None),
    };
    let pick = |want: &PermKind, prefer: Option<&str>| {
        offered
            .iter()
            .filter(|(k, _)| k == want)
            .find(|(_, d)| prefer.is_none_or(|p| d.as_str() == Some(p)))
            .map(|(_, d)| d.clone())
    };
    let decision = kinds.iter().find_map(|k| match k {
        PermKind::RejectOnce => pick(k, Some("decline")).or_else(|| pick(k, None)),
        _ => pick(k, None),
    });
    let answer = |d| if whole { d } else { json!({"decision": d}) };
    (ask, decision.map(answer))
}

/// A command as a button names it: its first line, at most `SHORT` characters (an ellipsis when cut).
fn short_command(command: &str) -> String {
    const SHORT: usize = 48;
    let first = command.lines().next().unwrap_or_default();
    let cut = command.lines().count() > 1 || first.chars().count() > SHORT;
    let kept: String = first.chars().take(SHORT).collect();
    if cut {
        format!("{}\u{2026}", kept.trim_end())
    } else {
        kept
    }
}

/// Every open ask, cancelled (an interrupt, or the turn's end): approvals `cancel`, questions unanswered.
pub(super) fn cancel_all(asks: &mut HashMap<RpcId, Ask>, o: &mut Output) {
    for (id, ask) in asks.drain() {
        let result = match ask {
            Ask::Approval(_) => json!({"decision": "cancel"}),
            Ask::Tool(_) => json!({"action": "cancel"}),
            Ask::Question => json!({"answers": {}}),
        };
        o.lines.push(Outgoing::respond(&id, result));
    }
}
