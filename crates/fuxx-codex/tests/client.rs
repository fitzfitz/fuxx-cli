//! M11ax Task 3: Codex's `codex app-server`, driven by the real runs recorded in Task 0 (note 96).

mod common;

use common::*;
use fuxx_acp::{
    AcpAction, AcpEvent, AgentClient, CompactionState, FormAnswer, LimitStatus, PermKind,
    PlanState, StopReason, ToolContent, ToolKind,
};
use serde_json::json;

const PLAIN: &str = include_str!("fixtures/codex-plain.jsonl");
const TOOLS: &str = include_str!("fixtures/codex-tools.jsonl");
const DENY: &str = include_str!("fixtures/codex-deny.jsonl");
const CANCEL: &str = include_str!("fixtures/codex-cancel.jsonl");
const RICH: &str = include_str!("fixtures/codex-rich.jsonl");
const LOAD: &str = include_str!("fixtures/codex-load.jsonl");
const ACCOUNT_NONE: &str = include_str!("fixtures/codex-account-none.jsonl");

fn plain() -> String {
    renumber(PLAIN, &[(1, 1), (3, 3), (4, 4), (5, 5)])
}

#[test]
fn hello_is_initialize_with_the_experimental_api() {
    let mut c = client(None);
    let out = c.hello();
    let init = parse(&out[0]);
    assert_eq!(init["method"], "initialize");
    assert_eq!(init["id"], 1);
    assert_eq!(init["params"]["clientInfo"]["name"], "fuxx");
    assert_eq!(init["params"]["capabilities"]["experimentalApi"], true);
}

#[test]
fn after_initialize_it_reads_the_account_the_models_and_starts_a_thread() {
    let mut c = client(None);
    c.hello();
    let (_, out) = feed(&mut c, &renumber(PLAIN, &[(1, 1)]));
    let methods: Vec<String> = out
        .iter()
        .map(|l| parse(l)["method"].as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(
        methods,
        ["initialized", "account/read", "model/list", "thread/start"]
    );
    let start = &sent(&out, "thread/start")[0];
    assert_eq!(start["id"], 4);
    assert_eq!(start["params"]["cwd"], "/tmp/fx");
    assert_eq!(start["params"]["approvalPolicy"], "on-request");
    assert_eq!(start["params"]["sandbox"], "workspace-write");
}

#[test]
fn codex_plain_turn_fixture() {
    let (_, events, out) = turn("Reply with exactly: hello from fuxx", &plain());
    let prompt = &sent(&out, "turn/start")[0];
    assert_eq!(prompt["id"], 5);
    assert_eq!(prompt["params"]["input"][0]["type"], "text");
    assert_eq!(
        prompt["params"]["input"][0]["text"],
        "Reply with exactly: hello from fuxx"
    );
    insta::assert_debug_snapshot!(story(events));
}

#[test]
fn codex_models_and_modes() {
    let (_, events, _) = turn("hi", &plain());
    let catalog = events
        .iter()
        .rev()
        .find_map(|e| match e {
            AcpEvent::Catalog(c) => Some(c.clone()),
            _ => None,
        })
        .expect("Codex's menus");
    let modes: Vec<&str> = catalog.modes.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(modes, ["read-only", "auto", "full-access", "plan"]);
    assert_eq!(catalog.current_mode.as_deref(), Some("auto"));
    assert_eq!(catalog.current("model"), Some("gpt-6-luna"));
    let models = catalog
        .options
        .iter()
        .find(|o| o.category.as_deref() == Some("model"))
        .unwrap();
    assert_eq!(
        models
            .choices
            .iter()
            .map(|c| c.value.as_str())
            .collect::<Vec<_>>(),
        ["gpt-6-luna", "gpt-5.6-luna"]
    );
    assert_eq!(catalog.current("thought_level"), Some("medium"));
    let efforts = catalog
        .options
        .iter()
        .find(|o| o.category.as_deref() == Some("thought_level"))
        .unwrap();
    assert_eq!(efforts.choices.len(), 5);
    assert!(events.iter().any(|e| matches!(
        e,
        AcpEvent::Started { model: Some(m), .. } if m == "gpt-6-luna"
    )));
}

#[test]
fn a_mode_and_a_model_go_on_the_next_turn() {
    let mut c = client(None);
    c.hello();
    feed(&mut c, &renumber(PLAIN, &[(1, 1), (3, 3), (4, 4)]));
    let mut out = c.act(AcpAction::SetMode("plan".into())).lines;
    out.extend(
        c.act(AcpAction::SetConfig {
            option: "model".into(),
            value: "gpt-5.6-luna".into(),
        })
        .lines,
    );
    out.extend(
        c.act(AcpAction::SetConfig {
            option: "effort".into(),
            value: "low".into(),
        })
        .lines,
    );
    out.extend(c.act(send("plan it")).lines);
    let p = &sent(&out, "turn/start")[0]["params"];
    assert_eq!(p["collaborationMode"]["mode"], "plan");
    assert_eq!(p["collaborationMode"]["settings"]["model"], "gpt-5.6-luna");
    assert_eq!(
        p["collaborationMode"]["settings"]["reasoning_effort"],
        "low"
    );
    assert_eq!(p["approvalPolicy"], "on-request");

    let mut out = c.act(AcpAction::SetMode("read-only".into())).lines;
    // The first turn is still running: the next message waits for its end.
    out.extend(c.act(send("look only")).lines);
    assert!(sent(&out, "turn/start").is_empty());
}

#[test]
fn a_mode_change_says_applied() {
    let mut c = client(None);
    c.hello();
    feed(&mut c, &renumber(PLAIN, &[(1, 1), (3, 3), (4, 4)]));
    let events = c.act(AcpAction::SetMode("full-access".into())).events;
    assert!(events.contains(&AcpEvent::Mode("full-access".into())));
    assert!(events.iter().any(|e| matches!(
        e,
        AcpEvent::Applied { value, refused: None, .. } if value == "full-access"
    )));
}

#[test]
fn codex_command_approval_round_trip() {
    let fixture = renumber(TOOLS, &[(1, 1), (3, 4), (4, 5)]);
    let mut c = client(None);
    c.hello();
    c.act(send("ls"));
    let (events, rest) = until_asked(&mut c, &fixture);
    let ask = events
        .iter()
        .find_map(|e| match e {
            AcpEvent::Permission(p) => Some(p.clone()),
            _ => None,
        })
        .expect("Codex asks before running ls");
    assert_eq!(ask.call.title, "ls");
    assert_eq!(ask.call.kind, ToolKind::Execute);
    let kinds: Vec<&PermKind> = ask.options.iter().map(|o| &o.kind).collect();
    assert!(kinds.contains(&&PermKind::AllowOnce));
    assert!(kinds.contains(&&PermKind::RejectOnce));
    let out = c
        .act(AcpAction::Allow {
            ask: ask.ask.clone(),
        })
        .lines;
    let answer = parse(&out[0]);
    assert_eq!(answer["id"], json!(0));
    assert_eq!(answer["result"]["decision"], "accept");
    // The rest of the turn: the command's output and the end.
    let (more, _) = feed(&mut c, &rest.join("\n"));
    assert!(more.iter().any(|e| matches!(
        e,
        AcpEvent::ToolFinished { ok: true, output: Some(o), .. } if o.contains("calc.py")
    )));
    assert!(more.contains(&AcpEvent::TurnDone {
        stop: StopReason::EndTurn
    }));
}

#[test]
fn a_denied_command_answers_decline_or_cancel() {
    let fixture = renumber(DENY, &[(1, 1), (3, 4), (4, 5)]);
    let mut c = client(None);
    c.hello();
    c.act(send("ls"));
    let (events, _) = until_asked(&mut c, &fixture);
    let ask = events
        .iter()
        .find_map(|e| match e {
            AcpEvent::Permission(p) => Some(p.ask.clone()),
            _ => None,
        })
        .unwrap();
    let answer = parse(&c.act(AcpAction::Deny { ask }).lines[0]);
    // This run offered accept / accept-with-amendment / cancel: no decline, so Deny cancels.
    assert_eq!(answer["result"]["decision"], "cancel");
}

#[test]
fn codex_file_change_is_a_diff() {
    let fixture = renumber(RICH, &[(1, 1), (4, 4), (5, 5), (6, 6)]);
    let mut c = client(None);
    c.hello();
    c.act(send("plan"));
    c.act(send("now implement it"));
    let (events, _) = feed(&mut c, &fixture);
    let edit = events
        .iter()
        .find_map(|e| match e {
            AcpEvent::ToolStarted(t) if t.kind == ToolKind::Edit => Some(t.clone()),
            _ => None,
        })
        .expect("the patch as a tool call");
    assert_eq!(
        edit.locations,
        [std::path::PathBuf::from("/tmp/fx/calc.py")]
    );
    assert!(matches!(&edit.content[0], ToolContent::Text(d) if d.contains("+def multiply")));
}

#[test]
fn codex_question_round_trip() {
    let fixture = renumber(RICH, &[(1, 1), (4, 4), (5, 5)]);
    let mut c = client(None);
    c.hello();
    c.act(send("ask me"));
    let (events, _) = until_asked(&mut c, &fixture);
    let q = events
        .iter()
        .find_map(|e| match e {
            AcpEvent::Question(q) => Some(q.clone()),
            _ => None,
        })
        .expect("Codex's question");
    assert_eq!(q.questions[0].key, "float_support");
    assert_eq!(
        q.questions[0].title,
        "Should `multiply` accept floating-point values?"
    );
    assert_eq!(q.questions[0].options[0].label, "Yes (Recommended)");
    assert!(q.questions[0].other_key.is_some());
    let out = c
        .act(AcpAction::Answer {
            ask: q.ask.clone(),
            answers: vec![FormAnswer {
                key: "float_support".into(),
                picked: vec!["Integers only".into()],
                other: None,
            }],
        })
        .lines;
    let answer = parse(&out[0]);
    assert_eq!(
        answer["result"]["answers"]["float_support"]["answers"],
        json!(["Integers only"])
    );
}

#[test]
fn codex_plan_updates() {
    let mut c = client(None);
    c.hello();
    feed(&mut c, &renumber(PLAIN, &[(1, 1), (3, 3), (4, 4)]));
    // The main thread's (M11bj: another thread's plan is a subagent's, not the tab's list).
    let line = r#"{"method":"turn/plan/updated","params":{"threadId":"01a23f6c-1684-7841-9f20-548fb471a273","turnId":"u","explanation":null,"plan":[{"step":"Read calc.py","status":"completed"},{"step":"Add multiply","status":"inProgress"},{"step":"Test","status":"pending"}]}}"#;
    let (events, _) = feed(&mut c, line);
    let AcpEvent::Plan(plan) = &events[0] else {
        panic!("a plan: {events:?}");
    };
    assert_eq!(
        plan.iter().map(|p| p.state).collect::<Vec<_>>(),
        [PlanState::Done, PlanState::Active, PlanState::Pending]
    );
    assert_eq!(plan[1].text, "Add multiply");
}

#[test]
fn codex_interrupt_stops_the_turn() {
    let fixture = renumber(CANCEL, &[(1, 1), (3, 4), (4, 5), (9000, 6)]);
    let mut c = client(None);
    c.hello();
    c.act(send("count"));
    let mut lines = fixture.lines();
    for line in lines.by_ref() {
        let started = c
            .on_line(line)
            .events
            .iter()
            .any(|e| matches!(e, AcpEvent::TextDelta { .. }));
        if started {
            break;
        }
    }
    let out = c.act(AcpAction::Interrupt).lines;
    let stop = &sent(&out, "turn/interrupt")[0];
    assert!(stop["params"]["threadId"].is_string());
    assert!(stop["params"]["turnId"].is_string());
    let rest: Vec<&str> = lines.collect();
    let (events, _) = feed(&mut c, &rest.join("\n"));
    assert!(events.contains(&AcpEvent::TurnDone {
        stop: StopReason::Cancelled
    }));
}

#[test]
fn interrupt_when_idle_writes_nothing() {
    let mut c = client(None);
    c.hello();
    feed(&mut c, &renumber(PLAIN, &[(1, 1), (3, 3), (4, 4)]));
    let o = c.act(AcpAction::Interrupt);
    assert!(o.lines.is_empty() && o.events.is_empty());
}

#[test]
fn codex_resume_reopens_the_thread() {
    let fixture = renumber(LOAD, &[(1, 1), (3, 4), (4, 5)]);
    let mut c = client(Some("01a23f6c-1684-7841-9f20-548fb471a273"));
    let mut out = c.hello();
    out.extend(c.act(send("What did I ask?")).lines);
    let (events, lines) = feed(&mut c, &fixture);
    out.extend(lines);
    let resume = &sent(&out, "thread/resume")[0];
    assert_eq!(
        resume["params"]["threadId"],
        "01a23f6c-1684-7841-9f20-548fb471a273"
    );
    // The earlier turn replays before the session starts: your message, then the reply.
    let started = events
        .iter()
        .position(|e| matches!(e, AcpEvent::Started { .. }))
        .unwrap();
    assert!(
        matches!(&events[0], AcpEvent::PastUser { text: t, .. } if t.starts_with("Reply with exactly"))
    );
    assert!(events[..started].iter().any(|e| matches!(
        e,
        AcpEvent::MessageDone { text, .. } if text == "hello from fuxx"
    )));
    assert!(events.contains(&AcpEvent::TurnDone {
        stop: StopReason::EndTurn
    }));
}

#[test]
fn a_failed_resume_starts_a_new_thread_with_a_notice() {
    let mut c = client(Some("gone"));
    c.hello();
    let init = renumber(PLAIN, &[(1, 1)]);
    let (_, out) = feed(&mut c, &init);
    assert_eq!(sent(&out, "thread/resume").len(), 1);
    let err = r#"{"id":4,"error":{"code":-32600,"message":"no rollout found for thread id gone"}}"#;
    let (events, out) = feed(&mut c, err);
    assert!(events.contains(&AcpEvent::Notice(fuxx_acp::RESUME_NOTICE.into())));
    assert_eq!(sent(&out, "thread/start").len(), 1);
}

#[test]
fn codex_login_needed_says_how() {
    let fixture = renumber(ACCOUNT_NONE, &[(1, 1), (3, 2)]);
    let mut c = client(None);
    c.hello();
    let (events, _) = feed(&mut c, &fixture);
    assert!(events.contains(&AcpEvent::Error(
        "Codex isn't logged in: run `codex login` in a terminal".into()
    )));
    // A message after it fails with the same words instead of waiting.
    let o = c.act(send("hi"));
    assert!(o.lines.is_empty());
    assert!(o.events.contains(&AcpEvent::TurnFailed(
        "Codex isn't logged in: run `codex login` in a terminal".into()
    )));
}

#[test]
fn codex_rate_limits_and_usage() {
    let (_, events, _) = turn("hi", &plain());
    let window = events
        .iter()
        .find_map(|e| match e {
            AcpEvent::RateLimit(w) => Some(w.clone()),
            _ => None,
        })
        .expect("Codex's usage window");
    assert_eq!(window.limit, "Monthly limit");
    assert_eq!(window.state, LimitStatus::Fine);
    assert_eq!(window.used_pct, Some(0));
    assert!(events.iter().any(|e| matches!(
        e,
        AcpEvent::Usage { used: 18990, size, .. } if *size > 0
    )));
}

#[test]
fn an_unknown_notification_is_ignored_and_an_unknown_request_refused() {
    let mut c = client(None);
    c.hello();
    let (events, out) = feed(
        &mut c,
        r#"{"method":"thread/readState/changed","params":{}}
{"method":"item/tool/call","id":7,"params":{}}"#,
    );
    assert!(events.is_empty());
    let refused = parse(&out[0]);
    assert_eq!(refused["id"], 7);
    assert_eq!(refused["error"]["code"], -32601);
}

#[test]
fn images_go_as_data_urls() {
    let mut c = client(None);
    c.hello();
    feed(&mut c, &renumber(PLAIN, &[(1, 1), (3, 3), (4, 4)]));
    let out = c
        .act(AcpAction::Send {
            text: "see".into(),
            images: vec![fuxx_acp::ImageBlock {
                mime_type: "image/png".into(),
                data: "AAAA".into(),
                path: "/tmp/fx/a.png".into(),
            }],
            files: Vec::new(),
            tag: None,
        })
        .lines;
    let input = &sent(&out, "turn/start")[0]["params"]["input"];
    assert_eq!(input[1]["type"], "image");
    assert_eq!(input[1]["url"], "data:image/png;base64,AAAA");
}

/// The review: Stop pressed before Codex answered `turn/start` (no turn id yet) is kept and sent once the id comes.
#[test]
fn an_interrupt_before_the_turn_id_is_sent_when_it_comes() {
    let fixture = renumber(CANCEL, &[(1, 1), (3, 4), (4, 5), (9000, 6)]);
    let mut c = client(None);
    c.hello();
    c.act(send("count"));
    let mut lines = fixture.lines();
    // Up to the thread's answer: the turn was asked for, Codex hasn't answered it.
    for line in lines.by_ref() {
        let thread_open = line.contains("\"id\":4") && line.contains("result");
        c.on_line(line);
        if thread_open {
            break;
        }
    }
    let early = c.act(AcpAction::Interrupt).lines;
    assert!(sent(&early, "turn/interrupt").is_empty(), "no turn id yet");
    let (_, out) = feed(&mut c, &lines.collect::<Vec<_>>().join("\n"));
    let stop = sent(&out, "turn/interrupt");
    assert_eq!(stop.len(), 1, "sent once the id came: {out:?}");
    assert!(stop[0]["params"]["turnId"].is_string());
}

/// The review: an exec-policy option's label names the command's first line only, cut to a button's length.
#[test]
fn a_long_command_makes_a_short_always_allow_label() {
    let ask = r#"{"id":0,"method":"item/commandExecution/requestApproval","params":{"threadId":"t","turnId":"u","itemId":"i","command":"x","availableDecisions":["accept",{"acceptWithExecpolicyAmendment":{"execpolicy_amendment":["bash","-lc","cat > notes.txt <<'EOF'\nline one\nline two\nEOF and a great deal more text after it"]}},"cancel"]}}"#;
    let mut c = client(None);
    c.hello();
    feed(&mut c, &renumber(PLAIN, &[(1, 1), (3, 4)]));
    c.act(send("go"));
    let (events, _) = feed(&mut c, ask);
    let p = events
        .iter()
        .find_map(|e| match e {
            AcpEvent::Permission(p) => Some(p.clone()),
            _ => None,
        })
        .expect("asked");
    let always = p
        .options
        .iter()
        .find(|o| o.kind == PermKind::AllowAlways)
        .unwrap();
    assert!(!always.name.contains('\n'), "{:?}", always.name);
    assert!(always.name.chars().count() <= 64, "{:?}", always.name);
    assert!(
        always
            .name
            .starts_with("Always allow `bash -lc cat > notes.txt"),
        "{:?}",
        always.name
    );
}

/// Codex's compaction step (the compaction chore, 2026-12-05): started, then done.
#[test]
fn context_compaction_items_report_compaction() {
    let (mut c, _, _) = turn("hi", &plain());
    let item = |method: &str| {
        json!({"jsonrpc": "2.0", "method": method,
               "params": {"item": {"type": "contextCompaction", "id": "k1"}}})
        .to_string()
    };
    let (started, _) = feed(&mut c, &item("item/started"));
    assert_eq!(
        started,
        vec![AcpEvent::Compaction {
            id: "k1".into(),
            state: CompactionState::Running
        }]
    );
    let (done, _) = feed(&mut c, &item("item/completed"));
    assert_eq!(
        done,
        vec![AcpEvent::Compaction {
            id: "k1".into(),
            state: CompactionState::Done
        }]
    );
}

/// A resumed thread's compaction replays as done, where it was.
#[test]
fn a_resumed_threads_compaction_is_replayed_done() {
    let mut c = client(Some("t1"));
    c.hello();
    let init = json!({"id": 1, "result": {}}).to_string();
    let resume = json!({"id": 4, "result": {"thread": {"id": "t1", "turns": [{"items": [
        {"type": "userMessage", "id": "u1", "content": [{"type": "text", "text": "hi"}]},
        {"type": "contextCompaction", "id": "k1"}
    ]}]}}})
    .to_string();
    let (events, _) = feed(&mut c, &format!("{init}\n{resume}"));
    assert!(
        events.contains(&AcpEvent::Compaction {
            id: "k1".into(),
            state: CompactionState::Done
        }),
        "{events:?}"
    );
}

/// Codex's limits (the compaction chore, 2026-12-05): asked once the thread opens, after the held message.
#[test]
fn the_limits_are_asked_once_the_thread_opens() {
    let (mut c, _, out) = turn("hi", &plain());
    let asked = sent(&out, "account/rateLimits/read");
    assert_eq!(asked.len(), 1, "{out:?}");
    // The held message goes first: turn/start keeps its id.
    assert_eq!(sent(&out, "turn/start")[0]["id"], 5);
    let answer = json!({"id": asked[0]["id"], "result": {"rateLimits": {
        "primary": {"usedPercent": 0, "windowDurationMins": 1440, "resetsAt": 1796515181},
        "secondary": {"usedPercent": 0, "windowDurationMins": 10080, "resetsAt": 1797033581}}}});
    let (events, _) = feed(&mut c, &answer.to_string());
    let windows: Vec<_> = events
        .iter()
        .filter(|e| matches!(e, AcpEvent::RateLimit(_)))
        .collect();
    assert_eq!(windows.len(), 2, "{events:?}");
}

#[test]
fn read_limits_asks_again() {
    let (mut c, _, _) = turn("hi", &plain());
    let o = c.act(AcpAction::ReadLimits);
    assert_eq!(sent(&o.lines, "account/rateLimits/read").len(), 1);
    // Not before the thread opens.
    let mut fresh = client(None);
    fresh.hello();
    assert!(fresh.act(AcpAction::ReadLimits).lines.is_empty());
}

/// Focus 4: a failed read (not logged in) says nothing.
#[test]
fn a_failed_limits_read_says_nothing() {
    let (mut c, _, out) = turn("hi", &plain());
    let id = sent(&out, "account/rateLimits/read")[0]["id"].clone();
    let error = json!({"id": id, "error": {"code": -32600, "message": "not logged in"}});
    let (events, lines) = feed(&mut c, &error.to_string());
    assert!(events.is_empty() && lines.is_empty(), "{events:?}");
}

#[test]
fn codex_new_and_compact_fail_after_a_failed_start() {
    let fixture = renumber(ACCOUNT_NONE, &[(1, 1), (3, 2)]);
    let mut c = client(None);
    c.hello();
    feed(&mut c, &fixture);
    let why = "Codex isn't logged in: run `codex login` in a terminal".to_string();
    for action in [AcpAction::NewSession, AcpAction::Compact] {
        let o = c.act(action);
        assert!(o.lines.is_empty());
        assert_eq!(o.events, [AcpEvent::TurnFailed(why.clone())]);
    }
}
