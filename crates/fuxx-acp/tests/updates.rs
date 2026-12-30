//! What the agent reports during a session (M11av Task 2): tool calls, the plan, modes and config options, `/`
//! commands, usage, suggestions, replayed history — and its permission requests with fuxx's answers.

mod common;

use common::*;
use fuxx_acp::{
    AcpAction, AcpEvent, Catalog, Cost, PermKind, PlanEntry, PlanState, RpcId, ToolCallId,
    ToolContent, ToolKind,
};
use serde_json::{Value, json};

/// A `session/update` line for session `s-new`.
fn update(u: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update": u}}).to_string()
}

const LS: &str = "Run the shell command ls in this folder with your shell tool and tell me how many entries it printed.";
const EDIT: &str = "Create a file notes.txt in this folder containing exactly the line: hi";

#[test]
fn agy_tools_fixture() {
    let (events, _) = drive(
        None,
        vec![send(LS), send(EDIT)],
        include_str!("fixtures/acp-agy-tools.jsonl"),
    );
    insta::assert_debug_snapshot!(story(events));
}

#[test]
fn claude_tools_fixture() {
    let actions = vec![AcpAction::SetMode("default".into()), send(LS), send(EDIT)];
    let (events, _) = drive(
        None,
        actions,
        include_str!("fixtures/acp-claude-tools.jsonl"),
    );
    let tools: Vec<AcpEvent> = story(events)
        .into_iter()
        .filter(|e| {
            matches!(
                e,
                AcpEvent::ToolStarted(_) | AcpEvent::ToolFinished { .. } | AcpEvent::Permission(_)
            )
        })
        .collect();
    insta::assert_debug_snapshot!(tools);
}

#[test]
fn tool_call_update_completed_and_failed() {
    let mut c = ready();
    let start = update(
        json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "ls", "kind": "execute",
                              "status": "pending"}),
    );
    let (events, _) = feed(&mut c, &start);
    let AcpEvent::ToolStarted(call) = &events[0] else {
        panic!("{events:?}")
    };
    assert_eq!(
        (call.title.as_str(), &call.kind),
        ("ls", &ToolKind::Execute)
    );
    let done = update(
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
                             "content": [{"type": "content", "content": {"type": "text", "text": "a\nb"}}]}),
    );
    let (events, _) = feed(&mut c, &done);
    assert_eq!(
        events.last(),
        Some(&AcpEvent::ToolFinished {
            id: ToolCallId("t1".into()),
            ok: true,
            output: Some("a\nb".into())
        })
    );
    let failed = update(
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": "failed"}),
    );
    let (events, _) = feed(&mut c, &failed);
    assert_eq!(
        events.last(),
        Some(&AcpEvent::ToolFinished {
            id: ToolCallId("t2".into()),
            ok: false,
            output: None
        })
    );
}

#[test]
fn a_diff_is_kept_and_unknown_content_is_other() {
    let mut c = ready();
    let line = update(
        json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Write", "kind": "edit",
        "content": [{"type": "diff", "path": "/tmp/fx/a.txt", "oldText": null, "newText": "hi\n"},
                    {"type": "terminal", "terminalId": "x"}]}),
    );
    let (events, _) = feed(&mut c, &line);
    let AcpEvent::ToolStarted(call) = &events[0] else {
        panic!("{events:?}")
    };
    assert_eq!(
        call.content,
        vec![
            ToolContent::Diff {
                path: "/tmp/fx/a.txt".into(),
                old: None,
                new: "hi\n".into()
            },
            ToolContent::Other
        ]
    );
}

#[test]
fn a_tool_call_closes_the_reply_before_it() {
    let mut c = ready();
    let lines = [
        update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Let me look."}})),
        update(json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "ls", "kind": "execute"})),
    ]
    .join("\n");
    let (events, _) = feed(&mut c, &lines);
    assert!(
        matches!(&events[1], AcpEvent::MessageDone { text, .. } if text == "Let me look."),
        "{events:?}"
    );
    assert!(matches!(&events[2], AcpEvent::ToolStarted(_)));
}

#[test]
fn plan_states_map() {
    let mut c = ready();
    let (events, _) = feed(
        &mut c,
        &update(json!({"sessionUpdate": "plan", "entries": [
        {"content": "Read main.rs", "priority": "high", "status": "completed"},
        {"content": "Add a test", "priority": "medium", "status": "in_progress"},
        {"content": "Run it", "priority": "low", "status": "pending"}]})),
    );
    assert_eq!(
        events,
        vec![AcpEvent::Plan(vec![
            PlanEntry {
                text: "Read main.rs".into(),
                state: PlanState::Done
            },
            PlanEntry {
                text: "Add a test".into(),
                state: PlanState::Active
            },
            PlanEntry {
                text: "Run it".into(),
                state: PlanState::Pending
            },
        ])]
    );
}

fn first_catalog(events: &[AcpEvent]) -> &Catalog {
    events
        .iter()
        .find_map(|e| {
            if let AcpEvent::Catalog(c) = e {
                Some(c)
            } else {
                None
            }
        })
        .expect("a catalog")
}

#[test]
fn claude_catalog_from_session_new_fixture() {
    let (events, _) = drive(
        None,
        vec![],
        include_str!("fixtures/acp-claude-plain.jsonl"),
    );
    let Some(AcpEvent::Started { model, .. }) = events
        .iter()
        .find(|e| matches!(e, AcpEvent::Started { .. }))
    else {
        panic!("no start")
    };
    assert_eq!(model.as_deref(), Some("opus"));
    let catalog = first_catalog(&events);
    let modes: Vec<&str> = catalog.modes.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        modes,
        [
            "default",
            "acceptEdits",
            "plan",
            "auto",
            "bypassPermissions"
        ]
    );
    assert_eq!(catalog.current_mode.as_deref(), Some("auto"));
    let options: Vec<(&str, Option<&str>)> = catalog
        .options
        .iter()
        .map(|o| (o.id.as_str(), o.category.as_deref()))
        .collect();
    assert_eq!(
        &options[..2],
        [("model", Some("model")), ("effort", Some("thought_level"))]
    );
}

#[test]
fn agy_catalog_has_modes_models_and_thinking_level() {
    let (events, _) = drive(None, vec![], include_str!("fixtures/acp-agy-plain.jsonl"));
    let catalog = first_catalog(&events);
    let modes: Vec<&str> = catalog.modes.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(modes, ["default", "accept-edits", "auto", "plan"]);
    assert!(
        catalog
            .options
            .iter()
            .any(|o| o.category.as_deref() == Some("model") && o.current == "gemini-4-neon")
    );
}

#[test]
fn commands_update_keeps_the_options() {
    let mut c = client(None);
    c.hello();
    let new = r#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s-new","configOptions":[{"id":"model","name":"Model","category":"model","type":"select","currentValue":"a","options":[{"value":"a","name":"A"}]}]}}"#;
    feed(&mut c, &format!("{INIT_OK}\n{new}"));
    let (events, _) = feed(
        &mut c,
        &update(json!({"sessionUpdate": "available_commands_update",
        "availableCommands": [{"name": "compact", "description": "Compact the conversation", "input": null}]})),
    );
    let catalog = first_catalog(&events);
    assert_eq!(catalog.commands.len(), 1);
    assert_eq!(catalog.commands[0].name, "compact");
    assert_eq!(catalog.options[0].id, "model");
}

#[test]
fn mode_update_is_a_mode_event() {
    let mut c = ready();
    let (events, _) = feed(
        &mut c,
        &update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"})),
    );
    assert_eq!(events, vec![AcpEvent::Mode("plan".into())]);
}

#[test]
fn set_mode_and_config_requests() {
    let mut c = ready();
    let mode = parse(&c.act(AcpAction::SetMode("plan".into())).lines[0]);
    assert_eq!(mode["method"], "session/set_mode");
    assert_eq!(
        mode["params"],
        json!({"sessionId": "s-new", "modeId": "plan"})
    );
    let config = parse(
        &c.act(AcpAction::SetConfig {
            option: "model".into(),
            value: "haiku".into(),
        })
        .lines[0],
    );
    assert_eq!(config["method"], "session/set_config_option");
    assert_eq!(
        config["params"],
        json!({"sessionId": "s-new", "configId": "model", "type": "id", "value": "haiku"})
    );
}

#[test]
fn settings_before_the_session_opens_go_first_after_it() {
    let mut c = client(None);
    c.hello();
    assert!(c.act(AcpAction::SetMode("plan".into())).lines.is_empty());
    assert!(c.act(send("hi")).lines.is_empty());
    let (_, out) = feed(&mut c, &format!("{INIT_OK}\n{NEW_OK}"));
    let methods: Vec<String> = out
        .iter()
        .map(|l| parse(l)["method"].as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(
        methods,
        ["session/new", "session/set_mode", "session/prompt"]
    );
}

#[test]
fn usage_update_keeps_tokens_and_cost() {
    let mut c = ready();
    let (events, _) = feed(
        &mut c,
        &update(
            json!({"sessionUpdate": "usage_update", "used": 53000, "size": 200000,
        "cost": {"amount": 0.045, "currency": "USD"}}),
        ),
    );
    assert_eq!(
        events,
        vec![AcpEvent::Usage {
            used: 53000,
            size: 200000,
            cost: Some(Cost {
                amount: 0.045,
                currency: "USD".into()
            })
        }]
    );
}

#[test]
fn suggestions_first_wins_and_an_empty_list_says_nothing() {
    let mut c = ready();
    let (events, _) = feed(
        &mut c,
        &update(
            json!({"sessionUpdate": "prompt_suggestions_update", "suggestions": [
        {"prompt": [{"type": "text", "text": "Run the tests"}]},
        {"prompt": [{"type": "text", "text": "Explain it"}]}]}),
        ),
    );
    assert_eq!(events, vec![AcpEvent::Suggestion("Run the tests".into())]);
    let (events, _) = feed(
        &mut c,
        &update(json!({"sessionUpdate": "prompt_suggestions_update", "suggestions": []})),
    );
    assert!(events.is_empty());
}

/// The agy tools fixture up to (and with) its permission request: the ask.
fn agy_permission() -> (fuxx_acp::AcpClient, RpcId) {
    let fixture = include_str!("fixtures/acp-agy-tools.jsonl");
    let mut c = client(None);
    c.hello();
    c.act(send(LS));
    c.act(send(EDIT));
    let upto: Vec<&str> = fixture
        .lines()
        .take_while(|l| !l.contains("session/request_permission"))
        .collect();
    feed(&mut c, &upto.join("\n"));
    let ask_line = fixture
        .lines()
        .find(|l| l.contains("session/request_permission"))
        .unwrap();
    let (events, out) = feed(&mut c, ask_line);
    assert!(out.is_empty(), "fuxx waits for you");
    let Some(AcpEvent::Permission(ask)) = events.last() else {
        panic!("{events:?}")
    };
    assert_eq!(ask.call.title, "File notes.txt");
    let kinds: Vec<&PermKind> = ask.options.iter().map(|o| &o.kind).collect();
    assert_eq!(kinds, [&PermKind::AllowOnce, &PermKind::RejectOnce]);
    let id = ask.ask.clone();
    (c, id)
}

fn chosen(line: &str) -> Value {
    parse(line)["result"]["outcome"].clone()
}

#[test]
fn allow_and_deny_answer_with_the_agents_options() {
    let (mut c, ask) = agy_permission();
    let out = c.act(AcpAction::Allow { ask }).lines;
    assert_eq!(
        chosen(&out[0]),
        json!({"outcome": "selected", "optionId": "allow"})
    );
    let (mut c, ask) = agy_permission();
    let out = c.act(AcpAction::Deny { ask }).lines;
    assert_eq!(
        chosen(&out[0]),
        json!({"outcome": "selected", "optionId": "deny"})
    );
}

#[test]
fn always_allow_picks_the_allow_always_option() {
    let mut c = ready();
    let ask = r#"{"jsonrpc":"2.0","id":"p1","method":"session/request_permission","params":{"sessionId":"s-new","toolCall":{"toolCallId":"t1","title":"Write a.txt","kind":"edit"},"options":[{"optionId":"allow-once","name":"Yes","kind":"allow_once"},{"optionId":"allow-with-updates","name":"Yes, always","kind":"allow_always"},{"optionId":"reject","name":"No","kind":"reject_once"}]}}"#;
    feed(&mut c, ask);
    let out = c
        .act(AcpAction::AlwaysAllow {
            ask: RpcId::Str("p1".into()),
        })
        .lines;
    assert_eq!(parse(&out[0])["id"], "p1");
    assert_eq!(
        chosen(&out[0]),
        json!({"outcome": "selected", "optionId": "allow-with-updates"})
    );
}

#[test]
fn interrupt_cancels_open_asks() {
    let (mut c, _) = agy_permission();
    let out = c.act(AcpAction::Interrupt).lines;
    let cancelled = out
        .iter()
        .filter(|l| chosen(l) == json!({"outcome": "cancelled"}))
        .count();
    assert_eq!(cancelled, 1);
    assert!(out.iter().any(|l| parse(l)["method"] == "session/cancel"));
}

#[test]
fn load_replay_gives_past_user_messages() {
    let fixture = include_str!("fixtures/acp-agy-load.jsonl");
    let (events, _) = drive(
        Some("3ec2e06d-d633-4db5-b673-36c7c4baa6f5"),
        vec![],
        fixture,
    );
    let i = events.iter().position(|e| {
        e == &AcpEvent::PastUser {
            text: "Reply with exactly: hello from fuxx".into(),
            id: None,
        }
    });
    let started = events
        .iter()
        .position(|e| matches!(e, AcpEvent::Started { .. }));
    assert!(i.is_some() && i < started, "{events:?}");
}

/// Your report, 2026-12-11: Claude announces a command before the model has written it (`rawInput: {}`, the title
/// "Terminal"); the call says its input is still to come until the input arrives. An agent that never sends an input
/// (Gemini) isn't waiting on one.
#[test]
fn a_call_announced_before_its_input_says_so() {
    let mut c = ready();
    let early = update(
        json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Terminal", "kind": "execute",
               "rawInput": {}, "status": "pending"}),
    );
    let (events, _) = feed(&mut c, &early);
    let AcpEvent::ToolStarted(call) = &events[0] else {
        panic!("{events:?}")
    };
    assert!(call.input_pending, "{call:?}");
    let input = update(
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "title": "ls",
               "rawInput": {"command": "ls"}}),
    );
    let (events, _) = feed(&mut c, &input);
    let AcpEvent::ToolUpdated(call) = &events[0] else {
        panic!("{events:?}")
    };
    assert!(!call.input_pending && call.title == "ls", "{call:?}");
    let gemini = update(
        json!({"sessionUpdate": "tool_call", "toolCallId": "t2", "title": "pwd", "kind": "execute",
               "status": "pending"}),
    );
    let (events, _) = feed(&mut c, &gemini);
    let AcpEvent::ToolStarted(call) = &events[0] else {
        panic!("{events:?}")
    };
    assert!(!call.input_pending, "{call:?}");
}
