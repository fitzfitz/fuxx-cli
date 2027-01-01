//! The app side of ACP (M11av Task 3): picking the protocol, the `+acp` provider ids, and the adapter that turns
//! `fuxx_acp`'s events into fuxx's `Event`s and fuxx's `Action`s into ACP actions.

use crate::agent_conversation::{Conversation, Item};
use crate::providers::protocol::{self, Protocol};
use crate::providers::test_support::{
    acp_start as start, acp_translator as translator, decode_lines as decode,
};
use crate::providers::{Action, Event, Past, Start, Translator, by_name};
use fuxx_base::config::Entry;
use serde_json::{Value, json};
use std::path::PathBuf;

fn method(line: &str) -> String {
    let v: Value = serde_json::from_str(line).unwrap();
    v["method"].as_str().unwrap_or("").to_string()
}

fn update(u: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new", "update": u}}).to_string()
}

const INIT_NEW: &str = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{\"loadSession\":true}}}\n\
                        {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"sessionId\":\"s-new\"}}";

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}

#[test]
fn a_tab_provider_id_carries_the_protocol() {
    assert_eq!(
        protocol::tab_provider("claude", Protocol::Acp),
        "claude+native"
    );
    assert_eq!(protocol::tab_provider("claude", Protocol::Stream), "claude");
    assert_eq!(protocol::split("agy+acp"), ("agy", Protocol::Acp));
    assert_eq!(protocol::split("agy"), ("agy", Protocol::Stream));
}

#[test]
fn by_name_routes_acp_ids_to_the_acp_twin() {
    let acp = by_name("claude+acp").unwrap();
    assert_eq!(acp.argv(&start(None)), ["claude-agent-acp"]);
    assert_eq!((acp.info().name, acp.info().label), ("claude", "Claude"));
    assert_ne!(
        by_name("claude").unwrap().argv(&start(None))[0],
        "claude-agent-acp"
    );
    assert_eq!(
        by_name("agy+acp").unwrap().argv(&start(None)),
        ["agy", "acp"]
    );
    assert!(by_name("aider+acp").is_none());
}

#[test]
fn the_adapter_plays_a_plain_turn() {
    let mut t = translator("agy+acp", &start(None));
    assert!(
        t.encode(&Action::Send {
            text: "Reply with exactly: hello from fuxx".into(),
            images: Vec::new(),
            id: None,
            files: Vec::new(),
        })
        .is_empty()
    );
    let (events, out) = decode(
        &mut t,
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-agy-plain.jsonl"),
    );
    assert!(
        out.iter().any(|l| method(l) == "session/prompt"),
        "the held message goes once the session opens"
    );
    assert!(events.contains(&Event::Started {
        conversation: "3ec2e06d-d633-4db5-b673-36c7c4baa6f5".into(),
        model: Some("gemini-4-neon".into())
    }));
    assert!(events.iter().any(
        |e| matches!(e, Event::MessageDone { text, parent: None, .. } if text == "hello from fuxx")
    ));
    assert!(matches!(
        events.last(),
        Some(Event::TurnDone {
            ok: true,
            message: None
        })
    ));
}

#[test]
fn usage_maps_to_percent_and_dollars() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let (events, _) = decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "usage_update", "used": 53000, "size": 200000,
        "cost": {"amount": 0.045, "currency": "USD"}}),
        ),
    );
    assert_eq!(
        events,
        [Event::Usage {
            context_pct: Some(27),
            cost_usd: Some(0.045)
        }]
    );
    let (events, _) = decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "usage_update", "used": 1, "size": 100,
        "cost": {"amount": 2.0, "currency": "EUR"}}),
        ),
    );
    assert_eq!(
        events,
        [Event::Usage {
            context_pct: Some(1),
            cost_usd: None
        }]
    );
}

#[test]
fn a_permission_is_todays_card_and_allow_answers_it() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let ask = r#"{"jsonrpc":"2.0","id":"p1","method":"session/request_permission","params":{"sessionId":"s-new","toolCall":{"toolCallId":"t1","title":"Write a.txt","kind":"edit"},"options":[{"optionId":"allow-once","name":"Yes","kind":"allow_once"},{"optionId":"allow-with-updates","name":"Yes, always","kind":"allow_always"},{"optionId":"reject","name":"No","kind":"reject_once"}]}}"#;
    let (events, _) = decode(&mut t, ask);
    let Some(Event::Permission {
        id,
        tool,
        what,
        always,
        ..
    }) = events.last()
    else {
        panic!("{events:?}")
    };
    assert!(id.ends_with(".p1"), "{id}");
    assert_eq!((tool.as_str(), what.as_str()), ("edit", "Write a.txt"));
    let id = id.clone();
    assert_eq!(always.as_deref(), Some("Yes, always"));
    let out = t.encode(&Action::Allow { id });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["result"]["outcome"]["optionId"], "allow-once");
}

#[test]
fn an_overlong_line_is_the_exact_error_row() {
    let mut t = translator("agy+acp", &start(None));
    assert_eq!(
        t.decode(r#"{"type":"fuxx_overlong"}"#),
        [Event::Error(
            "The agent sent a message over 8 MB; fuxx dropped it".into()
        )]
    );
}

#[test]
fn a_resume_replay_arrives_as_one_history() {
    let id = "3ec2e06d-d633-4db5-b673-36c7c4baa6f5";
    let mut t = translator("agy+acp", &start(Some(id)));
    let (events, _) = decode(
        &mut t,
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-agy-load.jsonl"),
    );
    let Some(Event::History(past)) = events.first() else {
        panic!("{events:?}")
    };
    assert!(
        matches!(&past[0], Past::You { text, .. } if text == "Reply with exactly: hello from fuxx")
    );
    assert!(past.iter().any(
        |p| matches!(p, Past::Event(Event::MessageDone { text, .. }) if text == "hello from fuxx")
    ));
    assert!(matches!(&events[1], Event::Started { conversation, .. } if conversation == id));
}

#[test]
fn a_tool_update_changes_its_row_and_names_its_file_once() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let (events, _) = decode(
        &mut t,
        &update(json!({"sessionUpdate": "tool_call", "toolCallId": "t1",
        "title": "Preparing file…", "kind": "edit"})),
    );
    assert!(
        matches!(&events[0], Event::ToolStarted { id, writes, .. } if id == "t1" && writes.is_empty())
    );
    let diff = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "title": "Write /tmp/fx/a.txt",
        "content": [{"type": "diff", "path": "/tmp/fx/a.txt", "oldText": null, "newText": "hi\n"}]});
    let (events, _) = decode(&mut t, &update(diff.clone()));
    let Some(Event::ToolChanged {
        summary,
        writes,
        detail,
        ..
    }) = events.first()
    else {
        panic!("{events:?}")
    };
    assert_eq!(summary.as_deref(), Some("Write /tmp/fx/a.txt"));
    assert_eq!(writes, &["/tmp/fx/a.txt".to_string()]);
    assert!(
        matches!(detail, Some(crate::providers::ToolDetail::Diff { unified, .. }) if unified.contains("+hi"))
    );
    let (events, _) = decode(&mut t, &update(diff));
    assert!(
        matches!(&events[0], Event::ToolChanged { writes, .. } if writes.is_empty()),
        "named once"
    );
}

#[test]
fn the_catalog_maps_models_efforts_and_mode() {
    let mut t = translator("claude+acp", &start(None));
    let (events, _) = decode(
        &mut t,
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-plain.jsonl"),
    );
    // The last catalog: the session's menus, then its `/` commands as the agent lists them.
    let Some(Event::Catalog(c)) = events.iter().rev().find(|e| matches!(e, Event::Catalog(_)))
    else {
        panic!()
    };
    assert_eq!(c.mode, None, "each ACP tab pins its own mode (I3)");
    assert!(events.contains(&Event::Mode("auto".into())));
    let opus = c
        .models
        .iter()
        .find(|m| m.id == "opus")
        .expect("opus offered");
    assert_eq!(opus.label, "Opus 5.5");
    assert!(!opus.efforts.is_empty(), "the effort option's levels");
    assert!(c.commands.iter().any(|cmd| cmd.name == "compact"));
}

#[test]
fn model_and_effort_use_the_agents_own_option_ids() {
    let mut claude = translator("claude+acp", &start(None));
    decode(
        &mut claude,
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-plain.jsonl"),
    );
    let out = claude.encode(&Action::SetEffort {
        effort: "high".into(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(
        (
            v["params"]["configId"].as_str(),
            v["params"]["value"].as_str()
        ),
        (Some("effort"), Some("high"))
    );
    let mut agy = translator("agy+acp", &start(None));
    decode(
        &mut agy,
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-agy-plain.jsonl"),
    );
    let out = agy.encode(&Action::SetEffort {
        effort: "low".into(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["params"]["configId"], "thought_level");
}

#[test]
fn a_start_mode_is_set_once_the_session_opens() {
    let mut s = start(None);
    s.mode = Some("plan".into());
    let mut t = translator("claude+acp", &s);
    let (_, out) = decode(&mut t, INIT_NEW);
    assert!(
        out.iter().any(|l| method(l) == "session/set_mode"),
        "{out:?}"
    );
}

#[test]
fn a_missing_program_says_how_to_install_it() {
    let claude = by_name("claude+acp").unwrap();
    let mut home = start(None);
    home.cwd = PathBuf::from("/");
    assert_eq!(
        claude
            .spawn_failure("No such file or directory (os error 2)", &home)
            .as_deref(),
        Some(
            "`claude-agent-acp` isn't installed. Install it with: `npm install -g @agentclientprotocol/claude-agent-acp`"
        )
    );
    assert_eq!(
        claude.spawn_failure("Permission denied (os error 13)", &home),
        None
    );
    assert!(
        by_name("agy+acp")
            .unwrap()
            .spawn_failure("No such file or directory (os error 2)", &home)
            .is_some()
    );
}

#[test]
fn history_and_tool_changes_reach_the_conversation() {
    let mut c = Conversation::new();
    c.apply(Event::History(vec![Past::You {
        text: "earlier".into(),
        id: None,
    }]));
    assert!(matches!(&c.items()[0], Item::You { text, .. } if text == "earlier"));
    c.apply(Event::ToolStarted {
        id: "t1".into(),
        name: "edit".into(),
        summary: "Preparing file…".into(),
        parent: None,
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    });
    c.apply(Event::ToolChanged {
        id: "t1".into(),
        summary: Some("Write a.txt".into()),
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
        parent: None,
    });
    assert!(
        matches!(c.items().last(), Some(Item::Tool { summary, .. }) if summary == "Write a.txt")
    );
}

/// A real turn with the real agent, through this adapter (by hand: `cargo test --bin fuxx real_turn -- --ignored`;
/// needs the agent installed and logged in, and spends a little of its quota; `FUXX_REAL_TURN=<agent>` runs one,
/// `FUXX_REAL_MODEL=<id>` picks its model).
fn real_turn(id: &str) -> Vec<Event> {
    use std::io::{BufRead, BufReader, Write};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    let provider = by_name(id).unwrap();
    let dir = fuxx_base::test_temp::dir(&format!("acp-real-{}", id.replace('+', "-")));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = start(None);
    s.cwd = dir.clone();
    s.model = std::env::var("FUXX_REAL_MODEL").ok(); // e.g. a model with quota left
    let argv = provider.argv(&s);
    let mut child = std::process::Command::new(&argv[0])
        .args(&argv[1..])
        .current_dir(&dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the agent starts");
    let mut stdin = child.stdin.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let stdout = child.stdout.take().unwrap();
    std::thread::spawn(move || {
        BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .for_each(|l| drop(tx.send(l)))
    });
    let mut t = provider.translator_for(&s, true);
    let send = Action::Send {
        text: "Reply with exactly: hello from fuxx".into(),
        images: Vec::new(),
        id: None,
        files: Vec::new(),
    };
    for line in t.hello().into_iter().chain(t.encode(&send)) {
        writeln!(stdin, "{line}").unwrap();
    }
    let (mut events, deadline) = (Vec::new(), Instant::now() + Duration::from_secs(120));
    while Instant::now() < deadline && !events.iter().any(|e| matches!(e, Event::TurnDone { .. })) {
        let Ok(line) = rx.recv_timeout(Duration::from_millis(500)) else {
            continue;
        };
        events.extend(t.decode(&line));
        for answer in t.take_lines() {
            writeln!(stdin, "{answer}").unwrap();
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    events
}

#[test]
#[ignore = "runs the real agents"]
fn real_turn_over_acp() {
    let only = std::env::var("FUXX_REAL_TURN").ok();
    let all = [
        "agy+acp",
        "claude+acp",
        "codex+native",
        "opencode+native",
        "gemini+native",
    ];
    for id in all
        .into_iter()
        .filter(|id| only.as_deref().is_none_or(|o| id.starts_with(o)))
    {
        let events = real_turn(id);
        assert!(
            events.iter().any(|e| matches!(e, Event::Started { .. })),
            "{id}: {events:?}"
        );
        assert!(
            events.iter().any(
                |e| matches!(e, Event::MessageDone { text, .. } if text.contains("hello from fuxx"))
            ),
            "{id}: {events:?}"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::TurnDone { ok: true, .. })),
            "{id}: {events:?}"
        );
    }
}

/// The first question in a fixture, read by the adapter after one message.
fn question_in(
    id: &str,
    fixture: &str,
) -> (Box<dyn Translator>, String, Vec<crate::providers::Question>) {
    let mut t = translator(id, &start(None));
    t.encode(&Action::Send {
        text: "Ask me".into(),
        images: Vec::new(),
        id: None,
        files: Vec::new(),
    });
    let (events, _) = decode(&mut t, fixture);
    let Some((ask, questions)) = events.into_iter().find_map(|e| match e {
        Event::Question { id, questions, .. } => Some((id, questions)),
        _ => None,
    }) else {
        panic!("no question")
    };
    (t, ask, questions)
}

#[test]
fn a_question_is_todays_card_and_its_answer_goes_back() {
    let (mut t, ask, questions) = question_in(
        "claude+acp",
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-question.jsonl"),
    );
    assert_eq!(
        (questions[0].header.as_str(), questions[0].text.as_str()),
        ("Greeting", "Which greeting should main.rs print?")
    );
    assert_eq!(questions[0].options.len(), 4);
    assert!(!questions[0].multi);
    let answers = vec![crate::providers::QAnswer {
        labels: vec!["Hi there!".into()],
        other: None,
    }];
    let out = t.encode(&Action::Answer { id: ask, answers });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(
        v["result"],
        json!({"action": "accept", "content": {"question_0": "Hi there!"}})
    );
}

#[test]
fn a_question_titled_as_a_question_reads_as_one() {
    let (_, _, questions) = question_in(
        "agy+acp",
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-agy-question.jsonl"),
    );
    assert_eq!(
        (questions[0].header.as_str(), questions[0].text.as_str()),
        ("", "Which greeting should main.rs print?")
    );
}

#[test]
fn skipping_a_question_declines_it() {
    let (mut t, ask, _) = question_in(
        "agy+acp",
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-agy-question.jsonl"),
    );
    let out = t.encode(&Action::Deny {
        id: ask,
        reason: None,
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["result"], json!({"action": "decline"}));
}

#[test]
fn a_subagent_is_a_lane_with_its_task() {
    let mut t = translator("claude+acp", &start(None));
    let open = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{}}}\n\
                {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"sessionId\":\"8fc368df-9f5b-4c68-a7e4-234f63e85576\"}}";
    decode(&mut t, open);
    let lines: Vec<&str> =
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-rich.jsonl")
            .lines()
            .filter(|l| l.contains("subagent_update") || l.contains("session_message"))
            .collect();
    let (events, _) = decode(&mut t, &lines.join("\n"));
    let Some(Event::SubagentStarted {
        id,
        label,
        kind,
        task,
        controls,
        ..
    }) = events.first()
    else {
        panic!("{events:?}")
    };
    assert_eq!(
        (id.as_str(), label.as_str(), kind.as_str()),
        (
            "aeae3593293aede09",
            "Count lines in README.md",
            "general-purpose"
        )
    );
    assert!(task.starts_with("Count the lines"));
    assert!(controls.stop);
    assert!(events.contains(&Event::SubagentEnded {
        id: "aeae3593293aede09".into(),
        end: crate::providers::LaneEnd::Done
    }));
}

#[test]
fn a_plan_approval_carries_the_plan() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let markdown = "# Plan: Add a test\n\n1. Write it\n2. Run it";
    decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call", "toolCallId": "p", "title": "Approve Plan",
        "kind": "switch_mode", "content": [{"type": "content", "content": {"type": "text", "text": markdown}}]}),
        ),
    );
    let ask = r#"{"jsonrpc":"2.0","id":5,"method":"session/request_permission","params":{"sessionId":"s-new","toolCall":{"toolCallId":"p","kind":"switch_mode"},"options":[{"optionId":"exit-plan-default","name":"Yes, and manually approve edits","kind":"allow_once"},{"optionId":"exit-plan-auto","name":"Yes, and use auto mode","kind":"allow_always"},{"optionId":"reject","name":"No, keep planning","kind":"reject_once"}]}}"#;
    let (events, _) = decode(&mut t, ask);
    let Some(Event::Permission {
        plan: Some(plan), ..
    }) = events.last()
    else {
        panic!("{events:?}")
    };
    assert_eq!(
        (plan.title.as_str(), plan.markdown.as_str()),
        ("Add a test", markdown)
    );
}

/// A Claude ACP tab with its session open as the rich fixture's main session.
fn claude_rich_open() -> Box<dyn Translator> {
    let mut t = translator("claude+acp", &start(None));
    let open = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{}}}\n\
                {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"sessionId\":\"8fc368df-9f5b-4c68-a7e4-234f63e85576\"}}";
    decode(&mut t, open);
    t
}

#[test]
fn a_subagents_tool_calls_land_in_its_lane() {
    let mut t = claude_rich_open();
    let lines: Vec<&str> =
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-rich.jsonl")
            .lines()
            .filter(|l| {
                l.contains("subagent_update")
                    || l.contains("session_message")
                    || l.contains("parentToolUseId")
            })
            .collect();
    let (events, _) = decode(&mut t, &lines.join("\n"));
    let parents: Vec<Option<&str>> = events
        .iter()
        .filter_map(|e| {
            if let Event::ToolStarted { parent, .. } = e {
                Some(parent.as_deref())
            } else {
                None
            }
        })
        .collect();
    assert!(
        !parents.is_empty() && parents.iter().all(|p| *p == Some("aeae3593293aede09")),
        "{parents:?}"
    );
}

#[test]
fn claudes_rate_limits_reach_the_usage_strip() {
    // The usage line is the plain recording's session's: the tab is opened as that session.
    let mut t = translator("claude+acp", &start(None));
    let open = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{}}}\n\
                {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"sessionId\":\"7f2140dc-6b97-47d4-898e-11b5af6944b2\"}}";
    decode(&mut t, open);
    let usage = include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-plain.jsonl")
        .lines()
        .find(|l| l.contains("_claude/rateLimit"))
        .unwrap();
    let (events, _) = decode(&mut t, usage);
    assert!(
        events.contains(&Event::RateLimit(crate::providers::RateLimit {
            limit: "Current session".into(),
            state: crate::providers::LimitState::Fine,
            resets_at: Some(1796287800),
            used_pct: Some(9),
        }))
    );
}

#[test]
fn stopping_a_lane_cancels_its_session() {
    let mut t = claude_rich_open();
    let out = t.encode(&Action::StopSubagent {
        lane: "aeae3593293aede09".into(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(
        (v["method"].as_str(), v["params"]["sessionId"].as_str()),
        (Some("session/cancel"), Some("aeae3593293aede09"))
    );
}

#[test]
fn an_agy_subagent_is_a_lane_before_its_calls() {
    let mut t = translator("agy+acp", &start(None));
    let open = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{}}}\n\
                {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"sessionId\":\"6be5c91f-d18f-4b57-bbe8-3434103e81f8\"}}";
    decode(&mut t, open);
    let child = "d7dc0b92-6342-44ac-8c54-c0f67b4a6a55";
    let lines: Vec<&str> =
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-agy-rich.jsonl")
            .lines()
            .filter(|l| l.contains(&format!("\"{child}:")))
            .collect();
    let (events, _) = decode(&mut t, &lines.join("\n"));
    assert!(
        matches!(&events[0], Event::SubagentStarted { id, label, .. } if id == child && label == "Subagent"),
        "{events:?}"
    );
    assert!(
        matches!(&events[1], Event::ToolStarted { parent: Some(p), .. } if p == child),
        "{events:?}"
    );
}

// The final review's fixes (C1, C2, I1–I6).

#[test]
fn a_childs_reply_is_in_its_lane_not_the_main_agents() {
    let mut t = claude_rich_open();
    let child = "aeae3593293aede09";
    let lines: Vec<&str> =
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-rich.jsonl")
            .lines()
            .filter(|l| {
                l.contains("subagent_update") || l.contains("session_message") || l.contains(child)
            })
            .collect();
    let (events, _) = decode(&mut t, &lines.join("\n"));
    assert!(
        events.iter().any(
            |e| matches!(e, Event::MessageDone { parent: Some(p), text, .. }
        if p == child && text.starts_with("README.md has 3 lines"))
        ),
        "{events:?}"
    );
    assert!(!events.iter().any(|e| matches!(
        e,
        Event::MessageDone { parent: None, .. } | Event::Catalog(_)
    )));
}

#[test]
fn a_switch_is_confirmed_to_the_tab() {
    use crate::providers::ChangeKind;
    let mut t = translator("claude+acp", &start(None));
    decode(
        &mut t,
        include_str!("../../../../../fuxx-acp/tests/fixtures/acp-claude-plain.jsonl"),
    );
    t.encode(&Action::SetMode {
        mode: "plan".into(),
    });
    let (events, _) = decode(&mut t, r#"{"jsonrpc":"2.0","id":3,"result":{}}"#);
    assert_eq!(
        events[0],
        Event::Applied {
            kind: ChangeKind::Mode,
            value: "plan".into(),
            ok: true
        }
    );
    t.encode(&Action::SetModel {
        model: "nope".into(),
    });
    let (events, _) = decode(
        &mut t,
        r#"{"jsonrpc":"2.0","id":4,"error":{"code":-32602,"message":"unknown model"}}"#,
    );
    assert_eq!(
        events[0],
        Event::Applied {
            kind: ChangeKind::Model,
            value: "nope".into(),
            ok: false
        }
    );
}

#[test]
fn a_session_that_cant_open_says_so_even_on_a_resume() {
    let mut t = translator("claude+acp", &start(Some("old")));
    let lines = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{}}}\n\
                 {\"jsonrpc\":\"2.0\",\"id\":2,\"error\":{\"code\":-32000,\"message\":\"Authentication required\"}}";
    let (events, _) = decode(&mut t, lines);
    assert!(
        events.contains(&Event::Error(
            "Claude isn't logged in: run `claude` in a terminal and type /login".into()
        )),
        "{events:?}"
    );
}

#[test]
fn each_question_of_a_form_reads_its_own_words() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let ask = json!({"jsonrpc": "2.0", "id": 9, "method": "elicitation/create", "params": {"sessionId": "s-new",
        "mode": "form", "message": "Please answer the following questions.", "requestedSchema": {"type": "object",
        "properties": {
            "question_0": {"type": "string", "title": "Colour", "description": "Which colour?", "oneOf": [{"const": "red", "title": "Red"}]},
            "question_1": {"type": "string", "description": "Which size?", "oneOf": [{"const": "s", "title": "Small"}]}}}}});
    let (events, _) = decode(&mut t, &ask.to_string());
    let Some(Event::Question { questions, .. }) = events.last() else {
        panic!("{events:?}")
    };
    let read: Vec<(&str, &str)> = questions
        .iter()
        .map(|q| (q.header.as_str(), q.text.as_str()))
        .collect();
    assert_eq!(read, [("Colour", "Which colour?"), ("", "Which size?")]);
}

#[test]
fn asking_main_about_a_lane_is_a_message() {
    let mut t = translator("agy+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let out = t.encode(&Action::About {
        lane: "x".into(),
        label: "Count".into(),
        text: "Why 3?".into(),
        id: None,
        live: false,
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    let text = v["params"]["prompt"][0]["text"].as_str().unwrap();
    assert!(
        text.starts_with("About your subagent \"Count\", which has finished:")
            && text.ends_with("Why 3?"),
        "{text}"
    );
}

#[test]
fn card_ids_differ_between_runs() {
    let ask = r#"{"jsonrpc":"2.0","id":0,"method":"session/request_permission","params":{"sessionId":"s-new","toolCall":{"toolCallId":"t1","title":"Write","kind":"edit"},"options":[{"optionId":"a","name":"Yes","kind":"allow_once"}]}}"#;
    let id = |t: &mut Box<dyn Translator>| match decode(t, ask).0.pop() {
        Some(Event::Permission { id, .. }) => id,
        other => panic!("{other:?}"),
    };
    let (mut one, mut two) = (
        translator("claude+acp", &start(None)),
        translator("claude+acp", &start(None)),
    );
    // Numbered as the tab numbers its runs (`AgentTab` counts each process it starts).
    one.set_run(1);
    two.set_run(2);
    decode(&mut one, INIT_NEW);
    decode(&mut two, INIT_NEW);
    assert_ne!(id(&mut one), id(&mut two));
}

#[test]
fn history_goes_only_into_a_chat_that_shows_nothing_yet() {
    let mut c = Conversation::new();
    c.apply(Event::Notice("Conversation restored".into()));
    let past = || {
        Event::History(vec![Past::You {
            text: "earlier".into(),
            id: None,
        }])
    };
    c.apply(past());
    c.apply(past());
    let yours = c
        .items()
        .iter()
        .filter(|i| matches!(i, Item::You { .. }))
        .count();
    assert_eq!(yours, 1, "a respawn's replay isn't shown twice");
}

#[test]
fn each_protocol_keeps_its_own_menus() {
    assert_eq!(
        by_name("claude+native").unwrap().catalog_key(),
        "claude+native"
    );
    assert_eq!(by_name("claude").unwrap().catalog_key(), "claude");
}

// The M11av review's minors (chore after M11av).
mod agents;
mod agents_toggle;
mod answered;
mod branching;
mod command_words;
mod compaction;
mod fresh;
mod limits;
mod minors;
mod native_name;
mod own_calls;
mod shells;
mod skills;

/// A Native Claude or agy tab reads usage as its terminal twin does (`/usage`, outside any conversation: the same CLI
/// and login); an agent fuxx runs only the Native way has no usage command.
#[test]
fn native_claude_and_agy_read_usage_as_their_twins_do() {
    for agent in ["claude", "agy"] {
        let native = by_name(&format!("{agent}+acp")).unwrap();
        let twin = by_name(agent).unwrap();
        assert!(native.usage_probe().is_some(), "{agent}");
        let argv = |p: &dyn crate::providers::Provider| p.usage_probe().map(|probe| probe.argv);
        assert_eq!(argv(native), argv(twin), "{agent}");
        assert_eq!(native.read_usage("{}"), twin.read_usage("{}"), "{agent}");
    }
    let opencode = by_name("opencode").unwrap().usage_probe().map(|p| p.argv);
    assert_eq!(opencode.unwrap(), ["opencode", "stats", "--days", "7"]);
    assert!(by_name("codex").unwrap().usage_probe().is_none());
}

/// The usage icon shows only for an agent with something to show (the compaction chore, 2026-12-05).
#[test]
fn which_agents_have_usage() {
    for id in ["claude+acp", "agy+acp", "codex", "opencode"] {
        assert!(by_name(id).unwrap().has_usage(), "{id}");
    }
    assert!(!by_name("gemini").unwrap().has_usage());
}

/// A tab's runs (a respawn after the agent ended) give their cards new ids, so an answer to an
/// old card never reaches the new process (I6); a translator its tab hasn't numbered is run 1, so
/// the ids are the same whatever else ran in the process.
#[test]
fn each_run_of_a_tab_gives_its_cards_new_ids() {
    let ask = r#"{"jsonrpc":"2.0","id":"p1","method":"session/request_permission","params":{"sessionId":"s-new","toolCall":{"toolCallId":"t1","title":"Write a.txt","kind":"edit"},"options":[{"optionId":"allow-once","name":"Yes","kind":"allow_once"}]}}"#;
    let card = |run: Option<u64>| {
        let mut t = translator("claude+acp", &start(None));
        if let Some(run) = run {
            t.set_run(run);
        }
        decode(&mut t, INIT_NEW);
        match decode(&mut t, ask).0.last() {
            Some(Event::Permission { id, .. }) => id.clone(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(card(None), "1.p1");
    assert_eq!(card(None), "1.p1", "the same, whatever ran before");
    assert_eq!(card(Some(2)), "2.p1");
    assert_ne!(card(Some(1)), card(Some(2)));
}
