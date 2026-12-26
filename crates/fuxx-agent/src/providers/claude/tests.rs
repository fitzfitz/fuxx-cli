use super::*;
use serde_json::{Value, json};

fn decode_all(p: &dyn Provider, text: &str) -> Vec<Event> {
    let mut t = p.translator();
    text.lines().flat_map(|l| t.decode(l)).collect()
}

// ---- M11ar: subagents ----

const SUBAGENTS: &str = include_str!("../fixtures/claude-subagents.jsonl");
const SUB_STOP: &str = include_str!("../fixtures/claude-subagent-stop.jsonl");
const SUB_ASK: &str = include_str!("../fixtures/claude-subagent-ask.jsonl");

fn started_of(ev: &[Event]) -> Vec<(String, String, String, String, bool)> {
    ev.iter()
        .filter_map(|e| match e {
            Event::SubagentStarted {
                id,
                label,
                kind,
                task,
                controls,
                ..
            } => Some((
                id.clone(),
                label.clone(),
                kind.clone(),
                task.clone(),
                controls.stop,
            )),
            _ => None,
        })
        .collect()
}

fn conversation_of(text: &str) -> crate::agent_conversation::Conversation {
    let mut c = crate::agent_conversation::Conversation::new();
    c.you("go".into(), Vec::new());
    for e in decode_all(&CLAUDE, text) {
        c.apply(e);
    }
    c
}

#[test]
fn task_started_becomes_a_lane() {
    let started = started_of(&decode_all(&CLAUDE, SUBAGENTS));
    assert_eq!(started.len(), 2, "two subagents: {started:?}");
    let (id, label, kind, task, stop) = &started[0];
    assert_eq!(
        id, "toolu_01A6dTWvtAdh452CDXHMraUZ",
        "keyed by the Agent call"
    );
    // A built-in type isn't a name: the description is.
    assert_eq!(label, "Read a.txt and report contents");
    assert_eq!(kind, "general-purpose");
    assert!(task.contains("a.txt"), "the task is its prompt: {task}");
    assert!(stop, "Claude can stop one");
    // A custom type is the name.
    let line = json!({"type":"system","subtype":"task_started","task_id":"t9",
            "tool_use_id":"toolu_x","description":"Review the diff","subagent_type":"code-reviewer",
            "task_type":"local_agent","prompt":"Review it"})
    .to_string();
    let ev = CLAUDE.translator().decode(&line);
    assert_eq!(started_of(&ev)[0].1, "code-reviewer");
    // A subagent's own Bash task (`local_bash`) is no lane.
    assert_eq!(started_of(&decode_all(&CLAUDE, SUB_STOP)).len(), 1);
}

#[test]
fn task_progress_becomes_progress() {
    let ev = decode_all(&CLAUDE, SUBAGENTS);
    let first = ev.iter().find_map(|e| match e {
        Event::SubagentProgress {
            id,
            tokens,
            tools,
            last_tool,
        } if id == "toolu_01A6dTWvtAdh452CDXHMraUZ" => Some((*tokens, *tools, last_tool.clone())),
        _ => None,
    });
    assert_eq!(first, Some((Some(25_997), Some(1), Some("Read".into()))));
}

#[test]
fn task_notification_ends_the_lane() {
    let end = |status: &str| {
        let mut t = CLAUDE.translator();
        t.decode(
            &json!({"type":"system","subtype":"task_started","task_id":"t1",
                "tool_use_id":"toolu_1","description":"d","subagent_type":"general-purpose",
                "task_type":"local_agent","prompt":"p"})
            .to_string(),
        );
        t.decode(
            &json!({"type":"system","subtype":"task_notification","task_id":"t1",
                "tool_use_id":"toolu_1","status":status,"summary":"no such file"})
            .to_string(),
        )
        .into_iter()
        .find_map(|e| match e {
            Event::SubagentEnded { id, end } if id == "toolu_1" => Some(end),
            _ => None,
        })
    };
    assert_eq!(end("completed"), Some(LaneEnd::Done));
    assert_eq!(end("failed"), Some(LaneEnd::Failed("no such file".into())));
    assert_eq!(end("killed"), Some(LaneEnd::Stopped));
    assert_eq!(end("stopped"), Some(LaneEnd::Stopped));
}

#[test]
fn two_subagents_keep_their_own_steps() {
    let c = conversation_of(SUBAGENTS);
    let lanes = c.lanes();
    assert_eq!(lanes.len(), 2);
    for lane in lanes {
        assert_eq!(
            c.lane_steps(&lane.id),
            1,
            "{}: its own Read only",
            lane.label
        );
        assert_eq!(
            lane.status,
            crate::agent_conversation::LaneStatus::Done,
            "{}",
            lane.label
        );
    }
}

#[test]
fn a_background_lane_ends_after_the_turn() {
    use crate::agent_conversation::LaneStatus;
    let mut c = crate::agent_conversation::Conversation::new();
    let mut t = CLAUDE.translator();
    let feed =
        |t: &mut Box<dyn Translator>, c: &mut crate::agent_conversation::Conversation, v: Value| {
            for e in t.decode(&v.to_string()) {
                c.apply(e);
            }
        };
    feed(
        &mut t,
        &mut c,
        json!({"type":"system","subtype":"task_started","task_id":"bg1",
            "tool_use_id":"toolu_bg","description":"Watch the build","subagent_type":"general-purpose",
            "task_type":"local_agent","is_backgrounded":true,"prompt":"watch"}),
    );
    feed(
        &mut t,
        &mut c,
        json!({"type":"result","subtype":"success","is_error":false,
            "result":"ok","session_id":"s"}),
    );
    assert_eq!(c.lane("toolu_bg").unwrap().status, LaneStatus::Working);
    feed(
        &mut t,
        &mut c,
        json!({"type":"system","subtype":"task_notification","task_id":"bg1",
            "tool_use_id":"toolu_bg","status":"completed","summary":"built"}),
    );
    assert_eq!(c.lane("toolu_bg").unwrap().status, LaneStatus::Done);
}

#[test]
fn a_foreground_lane_ends_with_the_turn() {
    // Review 5: a foreground subagent can't outlive Main's `result`; a background one can.
    let mut t = CLAUDE.translator();
    for (task, lane, bg) in [("f1", "toolu_f", false), ("b1", "toolu_b", true)] {
        t.decode(
            &json!({"type":"system","subtype":"task_started","task_id":task,
                "tool_use_id":lane,"description":"d","subagent_type":"general-purpose",
                "task_type":"local_agent","is_backgrounded":bg,"prompt":"p"})
            .to_string(),
        );
    }
    let ev = t.decode(
        &json!({"type":"result","subtype":"error_during_execution","is_error":true,
            "session_id":"s"})
        .to_string(),
    );
    let ended: Vec<&str> = ev
        .iter()
        .filter_map(|e| match e {
            Event::SubagentEnded {
                id,
                end: LaneEnd::Stopped,
            } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(ended, ["toolu_f"]);
}

// ---- The lanes chore (2026-11-24): resume, relay ----

const SUB_RESUME: &str = include_str!("../fixtures/claude-subagent-resume.jsonl");

#[test]
fn the_resume_fixture_says_it_is_synthetic() {
    assert!(
        lines_of(SUB_RESUME)[0]["synthetic"] == true,
        "marked synthetic until recorded"
    );
}

#[test]
fn a_resumed_subagent_goes_on_in_its_own_lane() {
    use crate::agent_conversation::LaneStatus;
    let ev = decode_all(&CLAUDE, SUB_RESUME);
    assert_eq!(
        started_of(&ev).len(),
        1,
        "one start: the second is a resume"
    );
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::SubagentResumed { id, said, .. }
                if id == "toolu_agent1"
                    && said.as_deref() == Some("Also read the fixtures folder"))),
        "the resume names the first lane and what Main said"
    );
    let c = conversation_of(SUB_RESUME);
    assert_eq!(c.lanes().len(), 1, "no \u{201c}Explore 2\u{201d}");
    assert_eq!(c.lanes()[0].status, LaneStatus::Done);
    assert_eq!(c.lane_steps("toolu_agent1"), 2, "both runs' steps");
}

#[test]
fn a_resume_reopens_then_its_end_closes() {
    use crate::agent_conversation::LaneStatus;
    let mut c = crate::agent_conversation::Conversation::new();
    let mut t = CLAUDE.translator();
    let mut statuses = Vec::new();
    for line in SUB_RESUME.lines() {
        for e in t.decode(line) {
            c.apply(e);
        }
        statuses.push(c.lane("toolu_agent1").map(|l| l.status.clone()));
    }
    let resumed = SUB_RESUME
        .lines()
        .position(|l| l.contains("\"run-2\""))
        .unwrap();
    assert_eq!(statuses[resumed - 1], Some(LaneStatus::Done), "done first");
    assert_eq!(statuses[resumed], Some(LaneStatus::Working), "reopened");
    assert_eq!(statuses.last().unwrap(), &Some(LaneStatus::Done), "closed");
}

#[test]
fn steps_under_the_resuming_call_land_in_the_lane() {
    let mut t = CLAUDE.translator();
    let resumed: Vec<&str> = SUB_RESUME
        .lines()
        .take_while(|l| !l.contains("toolu_grep1"))
        .collect();
    for l in resumed {
        t.decode(l);
    }
    let step = json!({"type":"assistant","parent_tool_use_id":"toolu_send1",
            "message":{"id":"m9","content":[{"type":"tool_use","id":"toolu_x","name":"Read",
            "input":{"file_path":"a"}}]}});
    let text = json!({"type":"stream_event","parent_tool_use_id":"toolu_send1",
            "api_message_id":"m9","event":{"type":"content_block_delta",
            "delta":{"type":"text_delta","text":"hi"}}});
    let mut parents = Vec::new();
    for v in [step, text] {
        for e in t.decode(&v.to_string()) {
            match e {
                Event::ToolStarted { parent, .. } | Event::TextDelta { parent, .. } => {
                    parents.push(parent)
                }
                _ => {}
            }
        }
    }
    assert_eq!(
        parents,
        [
            Some("toolu_agent1".to_string()),
            Some("toolu_agent1".to_string())
        ]
    );
}

#[test]
fn a_foreground_resume_ends_with_the_turn() {
    let mut t = CLAUDE.translator();
    let start = |call: &str, bg: bool| {
        json!({"type":"system","subtype":"task_started","task_id":"t1",
            "tool_use_id":call,"description":"Explore","subagent_type":"Explore",
            "task_type":"local_agent","is_backgrounded":bg,"prompt":"p"})
        .to_string()
    };
    t.decode(&start("toolu_a", true));
    t.decode(
        &json!({"type":"system","subtype":"task_notification","task_id":"t1",
            "status":"completed"})
        .to_string(),
    );
    let ev = t.decode(&start("toolu_s", false));
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::SubagentResumed { id, controls, .. }
                if id == "toolu_a" && !controls.message && controls.stop)),
        "{ev:?}"
    );
    let ev = t.decode(
        &json!({"type":"result","subtype":"success","is_error":false,"session_id":"s"}).to_string(),
    );
    assert!(
        ev.iter().any(
            |e| matches!(e, Event::SubagentEnded { id, end: LaneEnd::Stopped }
                if id == "toolu_a")
        ),
        "{ev:?}"
    );
}

#[test]
fn a_wake_says_nothing_from_main() {
    // An idle wake names the original Agent call: no new words from Main to show.
    let mut t = CLAUDE.translator();
    let start = json!({"type":"system","subtype":"task_started","task_id":"t1",
            "tool_use_id":"toolu_a","description":"Explore","subagent_type":"Explore",
            "task_type":"local_agent","is_backgrounded":true,"prompt":"Read the test setup"})
    .to_string();
    t.decode(&start);
    let ev = t.decode(&start);
    assert!(
        ev.iter().any(
            |e| matches!(e, Event::SubagentResumed { id, said: None, .. }
                if id == "toolu_a")
        ),
        "{ev:?}"
    );
}

#[test]
fn stop_after_resume_stops_the_same_task() {
    let mut t = CLAUDE.translator();
    for l in SUB_RESUME
        .lines()
        .take_while(|l| !l.contains("toolu_grep1"))
    {
        t.decode(l);
    }
    let out = t.encode(&Action::StopSubagent {
        lane: "toolu_agent1".into(),
    });
    assert_eq!(out.len(), 1);
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["request"]["task_id"], "a7c41e2b9d");
}

#[test]
fn claude_controls_say_message_only_in_the_background() {
    let ev = decode_all(&CLAUDE, SUB_RESUME);
    let controls = ev.iter().find_map(|e| match e {
        Event::SubagentStarted { controls, .. } => Some(*controls),
        _ => None,
    });
    assert_eq!(
        controls,
        Some(LaneControls {
            stop: true,
            message: true,
            woken_by_steps: false,
            without_call: false,
        })
    );
    assert!(CLAUDE.relays_to_subagents());
}

/// The subagent row chore: Claude's catch-all type names no kind ("Subagent"); Explore,
/// Plan and custom types do.
#[test]
fn general_purpose_is_a_generic_subagent_kind() {
    assert!(CLAUDE.generic_lane_kind("general-purpose"));
    assert!(CLAUDE.generic_lane_kind(""));
    assert!(!CLAUDE.generic_lane_kind("Explore"));
    assert!(!CLAUDE.generic_lane_kind("code-reviewer"));
}

#[test]
fn main_s_send_message_to_a_lane_passes_it_on() {
    let ev = decode_all(&CLAUDE, SUB_RESUME);
    assert!(
        ev.iter().any(|e| matches!(e, Event::PassedOn { call, lane }
                if call == "toolu_send1" && lane == "toolu_agent1")),
        "{ev:?}"
    );
}

fn relay_line(t: &mut Box<dyn Translator>, lane: &str) -> Value {
    let out = t.encode(&Action::Relay {
        lane: lane.into(),
        label: "Explore".into(),
        text: "Also check the docs".into(),
        id: Some("m-1".into()),
    });
    assert_eq!(out.len(), 1);
    serde_json::from_str(&out[0]).unwrap()
}

#[test]
fn a_relay_names_the_subagent_by_its_agent_id() {
    let mut t = CLAUDE.translator();
    for l in SUB_RESUME.lines().take(5) {
        t.decode(l);
    }
    let v = relay_line(&mut t, "toolu_agent1");
    assert_eq!(v["type"], "user");
    assert_eq!(v["uuid"], "m-1", "a message to Main like any other");
    let text = v["message"]["content"].as_str().unwrap();
    assert_eq!(
        text,
        "[fuxx relay] Pass the message below to your subagent \"Explore\" with SendMessage \
             (to: \"a7c41e2b9d\"), word for word. Don't act on it yourself. If that subagent has \
             finished, don't resume it: tell me instead.\n\nAlso check the docs"
    );
}

#[test]
fn relay_frame_round_trips() {
    let frame = relay_frame(
        "Say \"hi\"\nnow",
        Some("a7c41e2b9d"),
        "line one\n\nline two",
    );
    let parsed = relay_parse(&frame).expect("a relay");
    assert_eq!(parsed.label, "Say 'hi' now", "quotes and newlines cleaned");
    assert_eq!(parsed.agent.as_deref(), Some("a7c41e2b9d"));
    assert_eq!(parsed.text, "line one\n\nline two");
    assert!(!parsed.about);
    let long = "x".repeat(90);
    assert_eq!(
        relay_parse(&relay_frame(&long, None, "t")).unwrap().label,
        "x".repeat(60),
        "a label is cut to 60"
    );
    let about = about_frame("Explore", Some("a7c41e2b9d"), "What did it find?", false);
    assert_eq!(
        about,
        "[fuxx about] About your subagent \"Explore\" (a7c41e2b9d), which has finished \
             \u{2014} don't resume it.\n\nWhat did it find?"
    );
    let parsed = relay_parse(&about).expect("an about");
    assert!(parsed.about);
    assert_eq!(parsed.agent.as_deref(), Some("a7c41e2b9d"));
    assert_eq!(parsed.label, "Explore");
    assert_eq!(parsed.text, "What did it find?");
    assert!(relay_parse("hello").is_none(), "not a frame");
}

#[test]
fn a_relay_to_an_unknown_lane_still_sends() {
    let mut t = CLAUDE.translator();
    let v = relay_line(&mut t, "toolu_nobody");
    let text = v["message"]["content"].as_str().unwrap();
    assert!(
        text.starts_with(
            "[fuxx relay] Pass the message below to your subagent \"Explore\" with \
                 SendMessage, word for word."
        ),
        "{text}"
    );
    assert!(!text.contains("(to:"), "no agent id to name: {text}");
    let parsed = relay_parse(text).unwrap();
    assert_eq!(parsed.agent, None);
    assert_eq!(parsed.text, "Also check the docs");
}

#[test]
fn a_past_relay_shows_as_a_relay_not_its_frame() {
    let agent = json!({"type":"assistant","uuid":"a1","message":{"id":"m1","content":[
            {"type":"tool_use","id":"toolu_agent1","name":"Agent",
             "input":{"description":"Explore","subagent_type":"Explore","prompt":"Read"}}]}});
    let result = json!({"type":"user","uuid":"r1","message":{"content":[
            {"type":"tool_result","tool_use_id":"toolu_agent1","content":"Async agent launched successfully.\nagentId: a7c41e2b9d"}]}});
    let frame = relay_frame("Explore", Some("a7c41e2b9d"), "Also check the docs");
    let relay = json!({"type":"user","uuid":"u1","message":{"content": frame}});
    let unknown = relay_frame("Gone", Some("zzz"), "Hello there");
    let stray = json!({"type":"user","uuid":"u2","message":{"content": unknown}});
    let about = about_frame("Explore", Some("a7c41e2b9d"), "What did it find?", false);
    let asked = json!({"type":"user","uuid":"u3","message":{"content": about}});
    let send = json!({"type":"assistant","uuid":"a2","message":{"id":"m2","content":[
            {"type":"tool_use","id":"toolu_send1","name":"SendMessage",
             "input":{"to":"a7c41e2b9d","message":"Also check the docs"}}]}});
    let text = [agent, result, relay, send, stray, asked]
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    let past = transcript_events(&text);
    assert!(
        past.contains(&Past::Relay {
            text: "Also check the docs".into(),
            id: Some("u1".into()),
            to: "toolu_agent1".into(),
            about: false,
        }),
        "{past:?}"
    );
    assert!(past.contains(&Past::Relay {
        text: "What did it find?".into(),
        id: Some("u3".into()),
        to: "toolu_agent1".into(),
        about: true,
    }));
    assert!(
        past.contains(&Past::You {
            text: "Hello there".into(),
            id: Some("u2".into())
        }),
        "unmatched: a plain bubble with your words"
    );
    assert!(past.contains(&Past::Event(Event::PassedOn {
        call: "toolu_send1".into(),
        lane: "toolu_agent1".into()
    })));
    assert!(
        !past
            .iter()
            .any(|p| matches!(p, Past::You { text, .. } if text.contains("[fuxx"))),
        "the frame is never shown"
    );
}

#[test]
fn a_subagents_permission_says_who() {
    let ev = decode_all(&CLAUDE, SUB_ASK);
    let lane = started_of(&ev)[0].0.clone();
    let by = ev.iter().find_map(|e| match e {
        Event::Permission { by, .. } => Some(by.clone()),
        _ => None,
    });
    assert_eq!(by, Some(Some(lane)), "agent_id is the lane's task_id");
}

#[test]
fn a_message_read_is_taken() {
    // `--replay-user-messages`: Claude echoes each message when it reads it (recorded
    // 2026-11-22: a note sent mid-turn came back inside that turn, one `result` for both).
    let start = Start {
        tools: None,
        env: Vec::new(),
        cwd: PathBuf::from("/tmp/fx"),
        resume: None,
        new_id: None,
        mode: None,
        extra_args: Vec::new(),
        model: None,
        effort: None,
        branch: None,
    };
    assert!(
        CLAUDE
            .argv(&start)
            .iter()
            .any(|a| a == "--replay-user-messages")
    );
    let echo = json!({"type":"user","isReplay":true,
            "message":{"role":"user","content":"Also: what is 2+2?"},"session_id":"s"})
    .to_string();
    assert_eq!(
        CLAUDE.translator().decode(&echo),
        [Event::Taken { id: None }]
    );
    // A tool's result isn't a message of yours.
    let result = json!({"type":"user","message":{"role":"user","content":[
            {"type":"tool_result","tool_use_id":"t","content":"ok"}]}})
    .to_string();
    assert!(
        !CLAUDE
            .translator()
            .decode(&result)
            .contains(&Event::Taken { id: None })
    );
}

#[test]
fn a_refused_stop_says_so() {
    let mut t = CLAUDE.translator();
    let ev = t.decode(
        &json!({"type":"control_response","response":{"subtype":"error",
            "request_id":"fuxx-stop-a4dfa9abed5c81e02","error":"No such task"}})
        .to_string(),
    );
    assert_eq!(
        ev,
        [Event::Notice(
            "Couldn't stop the subagent: No such task".into()
        )]
    );
}

#[test]
fn stop_subagent_writes_stop_task() {
    let mut t = CLAUDE.translator();
    let mut lane = None;
    for l in SUBAGENTS.lines() {
        for e in t.decode(l) {
            if let Event::SubagentStarted { id, .. } = e {
                lane.get_or_insert(id);
            }
        }
    }
    let out = t.encode(&Action::StopSubagent {
        lane: lane.unwrap(),
    });
    assert_eq!(out.len(), 1);
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["type"], "control_request");
    assert_eq!(v["request"]["subtype"], "stop_task");
    assert_eq!(v["request"]["task_id"], "a4dfa9abed5c81e02");
    assert!(
        t.encode(&Action::StopSubagent {
            lane: "unknown".into()
        })
        .is_empty(),
        "an unknown lane writes nothing"
    );
}

#[test]
fn the_stop_fixture_ends_one_lane_only() {
    use crate::agent_conversation::LaneStatus;
    let c = conversation_of(SUB_STOP);
    assert_eq!(c.lanes().len(), 1);
    assert_eq!(c.lanes()[0].status, LaneStatus::Stopped);
    assert!(
        c.items().iter().any(|i| matches!(
            i,
            crate::agent_conversation::Item::Agent { parent: None, .. }
        )),
        "Main went on and answered"
    );
}

#[test]
fn history_restores_lanes_by_the_live_rule() {
    let agent = json!({"type":"assistant","message":{"id":"m1","role":"assistant","content":[
            {"type":"tool_use","id":"toolu_a","name":"Agent","input":{
                "description":"Find the config loader","subagent_type":"Explore",
                "prompt":"Find where config is loaded"}}]}});
    let side = json!({"type":"assistant","isSidechain":true,"message":{"id":"m2",
            "role":"assistant","content":[{"type":"text","text":"inside"}]}});
    let done = json!({"type":"user","message":{"role":"user","content":[
            {"type":"tool_result","tool_use_id":"toolu_a","content":"found it"}]}});
    let text = [agent, side, done]
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    let mut c = crate::agent_conversation::Conversation::new();
    c.past(transcript_events(&text));
    let lanes = c.lanes();
    assert_eq!(lanes.len(), 1);
    assert_eq!(lanes[0].id, "toolu_a");
    assert_eq!(
        lanes[0].label, "Find the config loader",
        "Explore is a built-in"
    );
    assert_eq!(lanes[0].kind, "Explore");
    assert_eq!(lanes[0].task, "Find where config is loaded");
    assert_eq!(lanes[0].status, crate::agent_conversation::LaneStatus::Done);
}

/// Spec B-A: the tab and the chat draw Claude's logo, not "CC".
#[test]
fn claude_and_agy_have_their_logos() {
    use crate::providers::Logo;
    assert_eq!(CLAUDE.info().logo, Some(Logo::Claude));
    assert_eq!(
        crate::providers::agy::AGY.info().logo,
        Some(Logo::Antigravity)
    );
    // The icons chore (2026-12-04): the native agents' marks.
    for (agent, logo) in [
        ("codex", Logo::Codex),
        ("gemini", Logo::Gemini),
        ("opencode", Logo::OpenCode),
    ] {
        let info = crate::providers::by_name(agent).map(|p| p.info().logo);
        assert_eq!(info, Some(Some(logo)), "{agent}");
    }
}

fn lines_of(text: &str) -> Vec<Value> {
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn text_fixture_streams_then_finishes() {
    let ev = decode_all(&CLAUDE, include_str!("../fixtures/claude-text.jsonl"));
    // The tab's own `initialize` answer (a `Catalog`) comes first, then `Started`.
    assert!(matches!(ev.first(), Some(Event::Catalog(_))));
    assert!(ev.iter().any(|e| matches!(e, Event::Started { .. })));
    assert!(ev.iter().any(|e| matches!(e, Event::TextDelta { .. })));
    assert!(matches!(ev.last(), Some(Event::TurnDone { ok: true, .. })));
    // The delta and the finished message share the API message id.
    let delta = ev.iter().find_map(|e| match e {
        Event::TextDelta { message, text, .. } => Some((message.clone(), text.clone())),
        _ => None,
    });
    let done = ev.iter().find_map(|e| match e {
        Event::MessageDone { message, text, .. } => Some((message.clone(), text.clone())),
        _ => None,
    });
    let (dm, dt) = delta.unwrap();
    let (fm, ft) = done.unwrap();
    assert!(dm.starts_with("msg_"));
    assert_eq!(dm, fm);
    assert_eq!(dt, "Hello!");
    assert_eq!(ft, "Hello!");
    // The turn's last Usage carries the recorded cost and a context percentage from the
    // last call (any before it are the live, cost-free readings).
    let usage = ev.iter().rev().find_map(|e| match e {
        Event::Usage {
            context_pct,
            cost_usd,
        } => Some((*context_pct, *cost_usd)),
        _ => None,
    });
    let (pct, cost) = usage.unwrap();
    assert!(pct.is_some());
    assert!((cost.unwrap() - 0.2116182).abs() < 1e-9);
}

#[test]
fn started_carries_session_and_model() {
    let ev = decode_all(&CLAUDE, include_str!("../fixtures/claude-text.jsonl"));
    assert_eq!(
        ev.iter().find(|e| matches!(e, Event::Started { .. })),
        Some(&Event::Started {
            conversation: "ed50a2b7-6678-4a7c-9ed9-cfa63240ae19".into(),
            model: Some("claude-opus-5-5".into()),
        })
    );
}

#[test]
fn tools_fixture_pairs_every_start_with_a_finish() {
    let ev = decode_all(&CLAUDE, include_str!("../fixtures/claude-tools.jsonl"));
    let started: Vec<&str> = ev
        .iter()
        .filter_map(|e| match e {
            Event::ToolStarted { id, .. } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    assert!(started.len() >= 4);
    for id in &started {
        let n = ev
            .iter()
            .filter(|e| matches!(e, Event::ToolFinished { id: f, .. } if f == id))
            .count();
        assert_eq!(n, 1, "tool {id} should finish exactly once");
    }
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ToolStarted { name, detail: Some(ToolDetail::Diff { path, unified }), .. }
            if name == "Edit" && path == "/tmp/fx/notes.txt"
                && unified.contains("-alpha") && unified.contains("+beta")
    )));
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ToolStarted { name, summary, detail: Some(ToolDetail::Command(c)), .. }
            if name == "Bash" && summary.starts_with("ls") && c == "ls"
    )));
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ToolStarted { name, summary, .. } if name == "Read" && summary == "notes.txt"
    )));
}

#[test]
fn a_hook_blocked_tool_finishes_not_ok() {
    let ev = decode_all(&CLAUDE, include_str!("../fixtures/claude-tools.jsonl"));
    let blocked = ev.iter().find_map(|e| match e {
        Event::ToolFinished {
            id,
            ok: false,
            summary,
            output,
        } => Some((id.clone(), summary.clone(), output.clone())),
        _ => None,
    });
    let (id, summary, output) = blocked.expect("a ToolFinished with ok: false");
    assert_eq!(id, "toolu_01K4WPuXdknzAP9dxJkA4stp");
    assert!(summary.starts_with("PreToolUse:Edit hook error"));
    assert!(summary.chars().count() <= 60);
    assert!(output.unwrap().contains("Fact-Forcing Gate"));
    // A normal result is ok and its summary is the first line.
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ToolFinished { ok: true, summary, .. } if summary == "notes.txt"
    )));
}

#[test]
fn deny_fixture_maps_the_denial_to_a_failed_tool() {
    let ev = decode_all(
        &CLAUDE,
        include_str!("../fixtures/claude-permission-deny.jsonl"),
    );
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ToolFinished { ok: false, summary, .. } if summary == "Not now"
    )));
}

#[test]
fn write_maps_to_an_all_added_diff() {
    let ev = decode_all(
        &CLAUDE,
        include_str!("../fixtures/claude-permission-allow.jsonl"),
    );
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ToolStarted { name, detail: Some(ToolDetail::Diff { path, unified }), .. }
            if name == "Write" && path.ends_with("hello.txt")
                && unified.contains("+hi") && !unified.contains("\n-")
    )));
}

#[test]
fn tool_texts_of_edit_multiedit_write_and_notebook() {
    let ins = |t: &str| EditText::Inserted(t.to_string());
    assert_eq!(
        tool_texts("Edit", &json!({"old_string": "a", "new_string": "b"})),
        vec![ins("b")]
    );
    assert_eq!(
        tool_texts(
            "Edit",
            &json!({"old_string": "a", "new_string": "", "replace_all": true})
        ),
        vec![EditText::Removed]
    );
    assert_eq!(
        tool_texts(
            "MultiEdit",
            &json!({"edits": [
                {"old_string": "a", "new_string": "b"},
                {"old_string": "c", "new_string": ""},
            ]})
        ),
        vec![ins("b"), EditText::Removed]
    );
    assert_eq!(
        tool_texts("Write", &json!({"content": "x"})),
        vec![EditText::WholeFile]
    );
    // A notebook edit, and an edit with no new text given, write their file with no note:
    // said so, not left as "no texts" (an agent that gives none gets the light way).
    assert_eq!(
        tool_texts("NotebookEdit", &json!({"new_source": "x"})),
        vec![EditText::NoNote]
    );
    assert_eq!(
        tool_texts("Edit", &json!({"old_string": "a"})),
        vec![EditText::NoNote]
    );
    assert_eq!(tool_texts("Edit", &json!({})), vec![EditText::NoNote]);
    assert_eq!(
        tool_texts("MultiEdit", &json!({"edits": [{"old_string": "a"}]})),
        vec![EditText::NoNote]
    );
    assert_eq!(tool_texts("MultiEdit", &json!({})), vec![EditText::NoNote]);
    assert!(tool_texts("Bash", &json!({"command": "ls"})).is_empty());
}

#[test]
fn claude_tools_fixture_edits_carry_their_new_text() {
    let tools = decode_all(&CLAUDE, include_str!("../fixtures/claude-tools.jsonl"));
    let texts: Vec<Vec<EditText>> = tools
        .iter()
        .filter_map(|e| match e {
            Event::ToolStarted { name, texts, .. } if name == "Edit" => Some(texts.clone()),
            _ => None,
        })
        .collect();
    assert!(
        texts.contains(&vec![EditText::Inserted("beta".to_string())]),
        "{texts:?}"
    );
}

#[test]
fn edit_tools_name_the_files_they_write() {
    let writes_of = |ev: &[Event], tool: &str| -> Vec<Vec<String>> {
        ev.iter()
            .filter_map(|e| match e {
                Event::ToolStarted { name, writes, .. } if name == tool => Some(writes.clone()),
                _ => None,
            })
            .collect()
    };
    let tools = decode_all(&CLAUDE, include_str!("../fixtures/claude-tools.jsonl"));
    // The recording carries each Edit twice: once with the input still empty (nothing to
    // name), once whole.
    let edits = writes_of(&tools, "Edit");
    assert!(
        edits.contains(&vec!["/tmp/fx/notes.txt".to_string()]),
        "{edits:?}"
    );
    assert!(
        edits
            .iter()
            .all(|w| w.is_empty() || w == &["/tmp/fx/notes.txt"])
    );
    assert!(writes_of(&tools, "Read").iter().all(|w| w.is_empty()));
    assert!(writes_of(&tools, "Bash").iter().all(|w| w.is_empty()));
    let allow = decode_all(
        &CLAUDE,
        include_str!("../fixtures/claude-permission-allow.jsonl"),
    );
    let wrote: Vec<Vec<String>> = writes_of(&allow, "Write")
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect();
    assert!(!wrote.is_empty());
    assert!(
        wrote
            .iter()
            .all(|w| w.len() == 1 && w[0].ends_with("hello.txt"))
    );
    let inline = |name: &str, input: Value| {
        let line = json!({"type":"assistant","parent_tool_use_id":null,"message":{"id":"m",
                "content":[{"type":"tool_use","id":"toolu_i","name":name,"input":input}]}})
        .to_string();
        writes_of(&CLAUDE.translator().decode(&line), name)
    };
    assert_eq!(
        inline("MultiEdit", json!({"file_path":"/tmp/fx/a.rs","edits":[]})),
        [["/tmp/fx/a.rs"]]
    );
    assert_eq!(
        inline("NotebookEdit", json!({"notebook_path":"/tmp/fx/n.ipynb"})),
        [["/tmp/fx/n.ipynb"]]
    );
}

/// Synthetic: this Claude build offers no TodoWrite, so no fixture has one. The shape is
/// the documented `input.todos[{content, status}]`.
#[test]
fn todo_write_maps_to_a_todo_event() {
    let line = json!({"type":"assistant","parent_tool_use_id":null,"message":{"id":"msg_x",
            "content":[{"type":"tool_use","id":"toolu_t","name":"TodoWrite","input":{"todos":[
                {"content":"Plan","status":"completed","activeForm":"Planning"},
                {"content":"Build","status":"in_progress","activeForm":"Building"},
                {"content":"Ship","status":"pending","activeForm":"Shipping"}]}}]}})
    .to_string();
    let ev = CLAUDE.translator().decode(&line);
    let item = |t: &str, s| TodoItem {
        text: t.into(),
        state: s,
    };
    assert_eq!(
        ev,
        vec![Event::Todo(vec![
            item("Plan", TodoState::Done),
            item("Build", TodoState::Active),
            item("Ship", TodoState::Pending),
        ])]
    );
}

#[test]
fn a_subagent_tool_keeps_its_parent() {
    let line = json!({"type":"assistant","parent_tool_use_id":"toolu_parent","message":{"id":"m",
            "content":[{"type":"tool_use","id":"toolu_c","name":"Grep","input":{"pattern":"foo"}}]}})
        .to_string();
    let ev = CLAUDE.translator().decode(&line);
    assert_eq!(
        ev[0],
        Event::ToolStarted {
            id: "toolu_c".into(),
            name: "Grep".into(),
            summary: "foo".into(),
            parent: Some("toolu_parent".into()),
            detail: None,
            writes: Vec::new(),
            texts: Vec::new(),
        }
    );
    // Its activity follows it (the agent activity chore).
    assert!(matches!(&ev[1..], [Event::Activity { id, .. }] if id == "toolu_c"));
}

fn permission_line() -> (String, Value) {
    let v = lines_of(include_str!("../fixtures/claude-permission-allow.jsonl"))
        .into_iter()
        .find(|v| v["request"]["subtype"] == "can_use_tool")
        .unwrap();
    (v.to_string(), v)
}

/// Claude's request to leave plan mode (the 2026-11-25 chores: "We cannot read it"): its
/// `plan` and `planFilePath`, read into a plan card's draft.
fn plan_line() -> (String, Value) {
    let v = lines_of(include_str!("../fixtures/claude-set-mode.jsonl"))
        .into_iter()
        .find(|v| v["request"]["tool_name"] == "ExitPlanMode")
        .unwrap();
    (v.to_string(), v)
}

#[test]
fn exit_plan_mode_is_a_plan() {
    let (line, req) = plan_line();
    let ev = CLAUDE.translator().decode(&line);
    let [
        Event::Permission {
            plan: Some(plan), ..
        },
    ] = ev.as_slice()
    else {
        panic!("not a plan card: {ev:?}");
    };
    assert_eq!(plan.title, "Create hello.txt");
    assert_eq!(
        plan.markdown,
        req["request"]["input"]["plan"].as_str().unwrap()
    );
    let file = plan.file.as_ref().expect("its file");
    assert!(
        file.ends_with(".claude/plans/create-a-file-named-silly-catmull.md")
            && !file.starts_with("~"),
        "{file:?}"
    );
}

/// Approve · auto-accept edits sends Claude's own mode switch; Approve · ask per edit a bare
/// allow; Keep planning your note.
#[test]
fn approving_a_plan_with_auto_accept_sets_the_mode() {
    let (line, req) = plan_line();
    let rid = req["request_id"].as_str().unwrap().to_string();
    let answer = |action: Action| -> Value {
        let mut t = CLAUDE.translator();
        t.decode(&line);
        let out = t.encode(&action);
        serde_json::from_str::<Value>(&out[0]).unwrap()["response"]["response"].clone()
    };
    let auto = answer(Action::AlwaysAllow { id: rid.clone() });
    assert_eq!(auto["behavior"], "allow");
    assert_eq!(
        auto["updatedPermissions"],
        json!([{"type": "setMode", "mode": "acceptEdits", "destination": "session"}])
    );
    let each = answer(Action::Allow { id: rid.clone() });
    assert_eq!(each["behavior"], "allow");
    assert!(each.get("updatedPermissions").is_none());
    let keep = answer(Action::Deny {
        id: rid,
        reason: Some("split step 2".into()),
    });
    assert_eq!(keep["behavior"], "deny");
    assert!(keep["message"].as_str().unwrap().contains("split step 2"));
}

/// Chore 26: Approve · Auto mode allows the plan and puts the session in Auto, as recorded
/// (`claude-plan-auto.jsonl`: Claude reports `permissionMode: "auto"` at once and the Write
/// after it asks nothing).
#[test]
fn approving_a_plan_into_auto_sets_auto() {
    assert_eq!(CLAUDE.plan_into_mode(), Some("auto"));
    let text = include_str!("../fixtures/claude-plan-auto.jsonl");
    let line = text
        .lines()
        .find(|l| l.contains("can_use_tool") && l.contains("ExitPlanMode"))
        .expect("the plan's request");
    let rid = serde_json::from_str::<Value>(line).unwrap()["request_id"]
        .as_str()
        .unwrap()
        .to_string();
    let mut t = CLAUDE.translator();
    t.decode(line);
    let out = t.encode(&Action::AllowInto {
        id: rid,
        mode: "auto".into(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    let r = &v["response"]["response"];
    assert_eq!(r["behavior"], "allow");
    assert!(
        r["updatedInput"]["plan"].is_string(),
        "its input, unchanged"
    );
    assert_eq!(
        r["updatedPermissions"],
        json!([{"type": "setMode", "mode": "auto", "destination": "session"}])
    );
    let after: Vec<Event> = text
        .lines()
        .skip_while(|l| !(l.contains("can_use_tool") && l.contains("ExitPlanMode")))
        .skip(1)
        .flat_map(|l| t.decode(l))
        .collect();
    assert!(
        after
            .iter()
            .any(|e| matches!(e, Event::Mode(m) if m == "auto"))
    );
    assert!(!after.iter().any(|e| matches!(e, Event::Permission { .. })));
}

#[test]
fn permission_request_decodes_to_a_card() {
    let (line, req) = permission_line();
    let ev = CLAUDE.translator().decode(&line);
    assert_eq!(ev.len(), 1);
    let Event::Permission {
        id,
        tool,
        what,
        detail,
        always,
        ..
    } = &ev[0]
    else {
        panic!("not a Permission: {ev:?}");
    };
    assert_eq!(id, req["request_id"].as_str().unwrap());
    assert_eq!(tool, "Write");
    assert_eq!(what, "hello.txt");
    // No readable form beyond its file: its input, for "Show input" (chore 25).
    assert!(detail.contains("\"file_path\"") && detail.contains('\n'));
    assert_eq!(always.as_deref(), Some("Allow all edits this session"));
}

#[test]
fn permission_request_round_trips() {
    let (line, req) = permission_line();
    let rid = req["request_id"].as_str().unwrap().to_string();
    let mut t = CLAUDE.translator();
    t.decode(&line);

    let out = t.encode(&Action::Allow { id: rid.clone() });
    assert_eq!(out.len(), 1);
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["type"], "control_response");
    assert_eq!(v["response"]["subtype"], "success");
    assert_eq!(v["response"]["request_id"], rid.as_str());
    assert_eq!(v["response"]["response"]["behavior"], "allow");
    assert_eq!(
        v["response"]["response"]["updatedInput"],
        req["request"]["input"]
    );
    assert!(
        v["response"]["response"]
            .get("updatedPermissions")
            .is_none()
    );

    // An answered request is forgotten, so each action below decodes the request afresh.
    t.decode(&line);
    let out = t.encode(&Action::AlwaysAllow { id: rid.clone() });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["response"]["response"]["behavior"], "allow");
    assert_eq!(
        v["response"]["response"]["updatedPermissions"],
        req["request"]["permission_suggestions"]
    );

    t.decode(&line);
    let out = t.encode(&Action::Deny {
        id: rid.clone(),
        reason: Some("Not now".into()),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["response"]["response"]["behavior"], "deny");
    assert_eq!(
        v["response"]["response"]["message"],
        "The user denied this in fuxx: Not now"
    );

    t.decode(&line);
    let out = t.encode(&Action::Deny {
        id: rid,
        reason: None,
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(
        v["response"]["response"]["message"],
        "The user denied this in fuxx."
    );
}

// ---- Batch 3, chore 8: the agent's question picker ----

const ASK: &str = include_str!("../fixtures/claude-ask.jsonl");

/// The fixture's `can_use_tool` request for AskUserQuestion, and the request.
fn ask_line() -> (String, Value) {
    let v = lines_of(ASK)
        .into_iter()
        .find(|v| v["request"]["subtype"] == "can_use_tool")
        .unwrap();
    (v.to_string(), v)
}

/// A translator that has seen the question; what it wrote for `action`, parsed.
fn answer_of(action: Action) -> Vec<Value> {
    let mut t = CLAUDE.translator();
    t.decode(&ask_line().0);
    t.encode(&action)
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn picked(labels: &[&str], other: Option<&str>) -> QAnswer {
    QAnswer {
        labels: labels.iter().map(|l| l.to_string()).collect(),
        other: other.map(String::from),
    }
}

const WITHDRAWN: &str = include_str!("../fixtures/claude-withdrawn.jsonl");

#[test]
fn the_withdrawn_fixture_says_it_is_synthetic() {
    assert!(
        lines_of(WITHDRAWN)[0]["synthetic"] == true,
        "marked synthetic until recorded"
    );
}

/// Claude 2.1.330 withdraws a pending ask with `control_cancel_request` (a Stop, the session
/// ending): the permission by its request id, the question by its tool call (the card's id).
#[test]
fn a_withdrawn_ask_settles_its_card_by_the_card_s_id() {
    let withdrawn: Vec<String> = decode_all(&CLAUDE, WITHDRAWN)
        .into_iter()
        .filter_map(|e| match e {
            Event::AskWithdrawn { id } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(
        withdrawn,
        vec!["req-perm-w1".to_string(), "toolu_ask_w1".to_string()],
        "an unknown request id says nothing"
    );
}

#[test]
fn a_withdrawn_ask_can_t_be_answered_after() {
    let mut t = CLAUDE.translator();
    for line in WITHDRAWN.lines() {
        t.decode(line);
    }
    assert!(
        t.encode(&Action::Allow {
            id: "req-perm-w1".into()
        })
        .is_empty()
    );
    assert!(
        t.encode(&Action::Answer {
            id: "toolu_ask_w1".into(),
            answers: vec![QAnswer::default()],
        })
        .is_empty()
    );
    assert!(
        t.encode(&Action::Deny {
            id: "toolu_ask_w1".into(),
            reason: None,
        })
        .is_empty()
    );
}

#[test]
fn the_ask_fixture_says_it_is_synthetic() {
    assert!(
        lines_of(ASK)[0]["synthetic"] == true,
        "marked synthetic until recorded"
    );
}

#[test]
fn ask_user_question_becomes_a_question_not_a_permission() {
    let ev = decode_all(&CLAUDE, ASK);
    assert!(
        !ev.iter().any(|e| matches!(e, Event::Permission { .. })),
        "{ev:?}"
    );
    let qs: Vec<&Event> = ev
        .iter()
        .filter(|e| matches!(e, Event::Question { .. }))
        .collect();
    assert_eq!(qs.len(), 1, "{ev:?}");
    let Event::Question { id, questions, by } = qs[0] else {
        unreachable!()
    };
    assert_eq!(id, "toolu_ask_1", "keyed by the tool call");
    assert_eq!(*by, None);
    assert_eq!(questions.len(), 3);
    let q = &questions[0];
    assert_eq!(q.header, "Test runner");
    assert_eq!(q.text, "Which test runner should I set up?");
    assert!(!q.multi);
    assert_eq!(q.options[0].label, "Vitest");
    assert_eq!(
        q.options[0].description,
        "Fast, Vite-native, Jest-compatible API"
    );
    assert!(q.options[0].preview.as_deref().unwrap().contains("vitest"));
    assert!(questions[1].multi);
    assert_eq!(questions[1].options[2].preview, None);
    // No header, no multiSelect, an option with no description: tolerated.
    let last = &questions[2];
    assert_eq!(last.header, "");
    assert!(!last.multi);
    assert_eq!(last.options[1].label, "No");
    assert_eq!(last.options[1].description, "");
    // Its tool's result closes it.
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::ToolFinished { id, ok: true, .. } if id == "toolu_ask_1"))
    );
}

#[test]
fn its_tool_row_is_not_shown() {
    let ev = decode_all(&CLAUDE, ASK);
    assert!(
        !ev.iter()
            .any(|e| matches!(e, Event::ToolStarted { name, .. } if name == "AskUserQuestion")),
        "{ev:?}"
    );
}

#[test]
fn an_answer_keeps_the_input_and_keys_answers_by_question_text() {
    let (_, req) = ask_line();
    let out = answer_of(Action::Answer {
        id: "toolu_ask_1".into(),
        answers: vec![
            picked(&["Jest"], None),
            picked(&["Lint"], None),
            picked(&["No"], None),
        ],
    });
    assert_eq!(out.len(), 1);
    let v = &out[0];
    assert_eq!(v["type"], "control_response");
    assert_eq!(v["response"]["request_id"], "req-ask-1", "the request's id");
    let r = &v["response"]["response"];
    assert_eq!(r["behavior"], "allow");
    let input = &r["updatedInput"];
    assert_eq!(input["questions"], req["request"]["input"]["questions"]);
    assert_eq!(
        input["answers"],
        json!({
            "Which test runner should I set up?": "Jest",
            "Which checks should run in CI?": "Lint",
            "Should I add a coverage report?": "No",
        })
    );
    assert!(r.get("response").is_none() && v["response"].get("response").is_some());
    // Answered once: a second answer writes nothing.
    let mut t = CLAUDE.translator();
    t.decode(&ask_line().0);
    let a = Action::Answer {
        id: "toolu_ask_1".into(),
        answers: Vec::new(),
    };
    assert_eq!(t.encode(&a).len(), 1);
    assert!(t.encode(&a).is_empty());
}

#[test]
fn an_unanswered_question_is_left_out_and_its_text_is_never_trimmed() {
    let line = json!({"type": "control_request", "request_id": "r1", "request": {
            "subtype": "can_use_tool", "tool_name": "AskUserQuestion", "tool_use_id": "t1",
            "input": {"questions": [
                {"question": "  Spaced?  ", "header": "S", "multiSelect": false,
                 "options": [{"label": "A", "description": ""}]},
                {"question": "Skipped?", "header": "K", "multiSelect": false,
                 "options": [{"label": "B", "description": ""}]}]}}})
    .to_string();
    let mut t = CLAUDE.translator();
    t.decode(&line);
    let out = t.encode(&Action::Answer {
        id: "t1".into(),
        answers: vec![picked(&["A"], None), QAnswer::default()],
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(
        v["response"]["response"]["updatedInput"]["answers"],
        json!({"  Spaced?  ": "A"})
    );
}

#[test]
fn multi_select_joins_with_comma_space_and_quotes_labels_with_commas() {
    let line = json!({"type": "control_request", "request_id": "r2", "request": {
            "subtype": "can_use_tool", "tool_name": "AskUserQuestion", "tool_use_id": "t2",
            "input": {"questions": [{"question": "Which?", "header": "W", "multiSelect": true,
                "options": [{"label": "Lint", "description": ""},
                            {"label": "Tests, fast", "description": ""},
                            {"label": "Say \"hi\"", "description": ""}]}]}}})
    .to_string();
    let mut t = CLAUDE.translator();
    t.decode(&line);
    let out = t.encode(&Action::Answer {
        id: "t2".into(),
        answers: vec![picked(&["Lint", "Tests, fast", "Say \"hi\""], None)],
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(
        v["response"]["response"]["updatedInput"]["answers"]["Which?"],
        "Lint, \"Tests, fast\", \"Say \\\"hi\\\"\""
    );
}

#[test]
fn other_text_is_the_answer_and_joins_picks_in_multi() {
    let out = answer_of(Action::Answer {
        id: "toolu_ask_1".into(),
        answers: vec![
            picked(&[], Some("Node's own test runner")),
            picked(&["Lint", "Type check"], Some("a11y audit")),
            picked(&[], None),
        ],
    });
    let answers = &out[0]["response"]["response"]["updatedInput"]["answers"];
    assert_eq!(
        answers,
        &json!({
            "Which test runner should I set up?": "Node's own test runner",
            "Which checks should run in CI?": "Lint, Type check, a11y audit",
        })
    );
}

#[test]
fn a_chosen_preview_goes_back_as_an_annotation() {
    let out = answer_of(Action::Answer {
        id: "toolu_ask_1".into(),
        answers: vec![picked(&["Vitest"], None), picked(&["Lint"], None)],
    });
    let r = &out[0]["response"]["response"]["updatedInput"];
    let preview = r["annotations"]["Which test runner should I set up?"]["preview"]
        .as_str()
        .expect("the preview");
    assert!(preview.starts_with("// vitest.config.ts"), "{preview}");
    assert!(
        r["annotations"]
            .get("Which checks should run in CI?")
            .is_none(),
        "no preview, no annotation"
    );
    assert!(
        r["annotations"]["Which test runner should I set up?"]
            .get("unanswered")
            .is_none()
    );
    // No preview chosen at all: no annotations.
    let out = answer_of(Action::Answer {
        id: "toolu_ask_1".into(),
        answers: vec![picked(&[], Some("mine"))],
    });
    assert!(
        out[0]["response"]["response"]["updatedInput"]
            .get("annotations")
            .is_none()
    );
}

#[test]
fn skip_denies_with_a_message() {
    let out = answer_of(Action::Deny {
        id: "toolu_ask_1".into(),
        reason: None,
    });
    assert_eq!(out.len(), 1);
    let v = &out[0];
    assert_eq!(v["response"]["request_id"], "req-ask-1");
    assert_eq!(
        v["response"]["response"],
        json!({"behavior": "deny", "message": "The user skipped these questions."})
    );
}

#[test]
fn an_unknown_id_writes_nothing() {
    let mut t = CLAUDE.translator();
    t.decode(&ask_line().0);
    let a = Action::Answer {
        id: "nope".into(),
        answers: vec![picked(&["Vitest"], None)],
    };
    assert!(t.encode(&a).is_empty());
    // The request's own id is not the question's.
    let a = Action::Answer {
        id: "req-ask-1".into(),
        answers: Vec::new(),
    };
    assert!(t.encode(&a).is_empty());
    assert!(
        CLAUDE
            .translator()
            .encode(&Action::Answer {
                id: "toolu_ask_1".into(),
                answers: Vec::new()
            })
            .is_empty()
    );
}

#[test]
fn a_malformed_question_falls_back_to_the_permission_card() {
    for input in [
        json!({}),
        json!({"questions": []}),
        json!({"questions": [{"header": "No text", "options": [{"label": "A"}]}]}),
        json!({"questions": [{"question": "No options?"}]}),
        json!({"questions": [{"question": "Bad option", "options": [{"description": "x"}]}]}),
    ] {
        let line = json!({"type": "control_request", "request_id": "r3", "request": {
                "subtype": "can_use_tool", "tool_name": "AskUserQuestion", "tool_use_id": "t3",
                "input": input}})
        .to_string();
        let mut t = CLAUDE.translator();
        let ev = t.decode(&line);
        assert!(
            matches!(ev.as_slice(), [Event::Permission { id, .. }] if id == "r3"),
            "{input}: {ev:?}"
        );
        // Allow still answers it (as the generic card always did).
        assert_eq!(t.encode(&Action::Allow { id: "r3".into() }).len(), 1);
    }
}

#[test]
fn a_subagents_question_says_who() {
    let mut t = CLAUDE.translator();
    t.decode(
        &json!({"type": "system", "subtype": "task_started", "task_id": "task1",
                "tool_use_id": "lane1", "task_type": "local_agent", "description": "Reader"})
        .to_string(),
    );
    let (_, mut req) = ask_line();
    req["request"]["agent_id"] = json!("task1");
    let ev = t.decode(&req.to_string());
    assert!(
        matches!(ev.as_slice(), [Event::Question { by: Some(b), .. }] if b == "lane1"),
        "{ev:?}"
    );
}

#[test]
fn history_replays_a_question() {
    let questions = lines_of(ASK)[2]["message"]["content"][0]["input"].clone();
    let asked = json!({"type": "assistant", "uuid": "a1", "message": {"id": "m1",
            "role": "assistant", "content": [{"type": "tool_use", "id": "toolu_h1",
            "name": "AskUserQuestion", "input": questions}]}});
    let result = json!({"type": "user", "uuid": "u1", "message": {"role": "user",
            "content": [{"type": "tool_result", "tool_use_id": "toolu_h1",
            "content": "User has answered your questions: …"}]}});
    let text = format!("{asked}\n{result}\n");
    let past = transcript_events(&text);
    let q = past
        .iter()
        .position(|p| matches!(p, Past::Event(Event::Question { id, .. }) if id == "toolu_h1"))
        .unwrap_or_else(|| panic!("{past:?}"));
    let done = past
        .iter()
        .position(
            |p| matches!(p, Past::Event(Event::QuestionReplied { id, .. }) if id == "toolu_h1"),
        )
        .expect("its result replies to it");
    assert!(q < done);
    assert!(!past.iter().any(|p| matches!(
        p,
        Past::Event(Event::ToolStarted { name, .. }) if name == "AskUserQuestion"
    )));
}

/// The fixture's question as a past `tool_use`, and a `user` line with its result.
fn past_ask(result: Value, extra: Value) -> String {
    let questions = lines_of(ASK)[2]["message"]["content"][0]["input"].clone();
    let asked = json!({"type": "assistant", "uuid": "a1", "message": {"id": "m1",
            "role": "assistant", "content": [{"type": "tool_use", "id": "toolu_h1",
            "name": "AskUserQuestion", "input": questions}]}});
    let mut done = json!({"type": "user", "uuid": "u1", "message": {"role": "user",
            "content": [result]}});
    if let Value::Object(more) = extra {
        for (k, v) in more {
            done[k] = v;
        }
    }
    format!("{asked}\n{done}\n")
}

fn replied(text: &str) -> Option<Option<Vec<QAnswer>>> {
    transcript_events(text).into_iter().find_map(|p| match p {
        Past::Event(Event::QuestionReplied { id, answers }) if id == "toolu_h1" => Some(answers),
        _ => None,
    })
}

/// The design review (fix 3): a restored answer keeps what you chose — each question matched
/// by its words, a multi-select split on ", " against its labels, the rest your own words.
#[test]
fn a_restored_answer_reads_back_its_picks_and_words() {
    let text = past_ask(
        json!({"type": "tool_result", "tool_use_id": "toolu_h1",
                "content": "User has answered your questions: \"Which test runner should I set up?\"=\"Vitest\", \"Which checks should run in CI?\"=\"Lint, Unit tests, a11y audit\", \"Should I add a coverage report?\"=\"Only for src/\". You can now continue with the user's answers in mind."}),
        json!({}),
    );
    assert_eq!(
        replied(&text),
        Some(Some(vec![
            picked(&["Vitest"], None),
            picked(&["Lint", "Unit tests"], Some("a11y audit")),
            picked(&[], Some("Only for src/")),
        ]))
    );
    // Its result is the reply: no tool row's result for it.
    assert!(
        !transcript_events(&text)
            .iter()
            .any(|p| matches!(p, Past::Event(Event::ToolFinished { id, .. }) if id == "toolu_h1"))
    );
}

/// The result's own record (`toolUseResult.answers`) is read when it is there; a question
/// left out is unanswered.
#[test]
fn a_restored_answer_prefers_the_result_record() {
    let text = past_ask(
        json!({"type": "tool_result", "tool_use_id": "toolu_h1",
                "content": "User has answered your questions: …"}),
        json!({"toolUseResult": {"answers": {
                "Which checks should run in CI?": "Type check, Lint"}}}),
    );
    assert_eq!(
        replied(&text),
        Some(Some(vec![
            QAnswer::default(),
            picked(&["Lint", "Type check"], None),
            QAnswer::default(),
        ]))
    );
}

/// A skipped question (fuxx's deny message) replays as skipped, not "Not answered".
#[test]
fn a_restored_skip_is_skipped() {
    let text = past_ask(
        json!({"type": "tool_result", "tool_use_id": "toolu_h1", "is_error": true,
                "content": "The user skipped these questions."}),
        json!({}),
    );
    assert_eq!(replied(&text), Some(None));
    // Another failure says nothing: the question expires.
    let text = past_ask(
        json!({"type": "tool_result", "tool_use_id": "toolu_h1", "is_error": true,
                "content": "Interrupted"}),
        json!({}),
    );
    assert_eq!(replied(&text), None);
}

#[test]
fn an_unknown_permission_id_encodes_nothing() {
    let mut t = CLAUDE.translator();
    assert!(t.encode(&Action::Allow { id: "nope".into() }).is_empty());
}

#[test]
fn bash_permission_shows_the_command_and_the_rule() {
    let v = lines_of(include_str!("../fixtures/claude-interrupt.jsonl"))
        .into_iter()
        .find(|v| v["request"]["subtype"] == "can_use_tool")
        .unwrap();
    let ev = CLAUDE.translator().decode(&v.to_string());
    let Event::Permission {
        tool,
        what,
        always,
        about,
        detail,
        ..
    } = &ev[0]
    else {
        panic!("{ev:?}")
    };
    assert_eq!(tool, "Bash");
    assert_eq!(what, "python3 -c 'import time; time.sleep(60)'");
    // Chore 25: its own description is the card's title; the command is its readable form,
    // so no raw input under it; the rule reads as the command.
    assert_eq!(
        about.as_deref(),
        v["request"]["input"]["description"].as_str()
    );
    assert!(about.is_some());
    assert_eq!(detail, "");
    assert_eq!(
        always.as_deref(),
        Some("Always allow python3 -c 'import time; time.sleep(60)'")
    );
}

/// Chore 25: a Bash rule reads as the command (a prefix rule's `:*` as " *"); another
/// tool's keeps its name.
#[test]
fn a_bash_rule_reads_as_its_command() {
    let rule = |tool: &str, content: &str| {
        describe_suggestion(&json!({"type": "addRules", "behavior": "allow",
                "rules": [{"toolName": tool, "ruleContent": content}]}))
    };
    assert_eq!(rule("Bash", "git commit:*"), "Always allow git commit *");
    assert_eq!(rule("Bash", "npm test"), "Always allow npm test");
    assert_eq!(
        rule("WebFetch", "domain:example.com"),
        "Always allow WebFetch(domain:example.com)"
    );
}

#[test]
fn history_reads_the_transcript() {
    let past = transcript_events(include_str!("../fixtures/claude-transcript.jsonl"));
    assert_eq!(
        past,
        vec![
            Past::You {
                text: "Say hello in one word".into(),
                id: Some("9ae3b190-4bf7-404f-ac4d-4678b6fd9c06".into()),
            },
            Past::Event(Event::MessageDone {
                message: "msg_011Cgz3BeeVjP3aWM4pjPKbD".into(),
                text: "Hello!".into(),
                parent: None,
            }),
            Past::You {
                text: "What single word did I ask you to say earlier? Answer in one word.".into(),
                id: Some("4d02f791-3abf-497c-b3fe-3503c2c8f4b2".into()),
            },
            Past::Event(Event::MessageDone {
                message: "msg_011Cgz3JJVyRZykwmNZqqJjR".into(),
                text: "Hello".into(),
                parent: None,
            }),
        ]
    );
}

/// A transcript holds tool calls in the stream's shapes, and lines that are not turns.
#[test]
fn history_keeps_tools_and_skips_meta_and_sidechain_lines() {
    let lines = [
        json!({"type":"user","message":{"role":"user","content":"fix it"}}),
        json!({"type":"user","isMeta":true,"message":{"role":"user","content":"<caveat>"}}),
        json!({"type":"assistant","message":{"id":"m1","content":[
                {"type":"tool_use","id":"t1","name":"Bash","input":{"command":"ls"}}]}}),
        json!({"type":"user","message":{"role":"user","content":[
                {"type":"tool_result","tool_use_id":"t1","content":"a.txt","is_error":false}]}}),
        json!({"type":"assistant","isSidechain":true,"message":{"id":"m2","content":[
                {"type":"text","text":"sub-agent"}]}}),
        json!({"type":"attachment","attachment":{}}),
    ];
    let text: String = lines.iter().map(|l| l.to_string() + "\n").collect();
    let past = transcript_events(&format!("{text}not json\n"));
    // Each tool event is followed by its activity (the agent activity chore).
    assert_eq!(past.len(), 5, "{past:?}");
    assert_eq!(past[0], Past::you("fix it"));
    assert!(matches!(&past[1], Past::Event(Event::ToolStarted { id, .. }) if id == "t1"));
    assert!(matches!(&past[2], Past::Event(Event::Activity { id, .. }) if id == "t1"));
    assert!(
        matches!(&past[3], Past::Event(Event::ToolFinished { id, ok: true, .. }) if id == "t1")
    );
    assert!(matches!(&past[4], Past::Event(Event::Activity { id, .. }) if id == "t1"));
}

/// Review fix (Minor 5): a `user` line of text blocks is what you said; Claude's own command
/// wrappers are not you: a slash command shows as you typed it, its output as a notice, an
/// interrupt as "Stopped", the rest of `<…>` wrappers not at all.
#[test]
fn history_reads_text_blocks_and_command_wrappers() {
    let user = |content: Value| json!({"type":"user","message":{"role":"user","content":content}});
    let lines = [
        user(
            json!([{"type":"text","text":"look at"},{"type":"image","source":{}},{"type":"text","text":"this"}]),
        ),
        user(json!(
            "<command-name>/compact</command-name>\n<command-message>compact</command-message>\n<command-args></command-args>"
        )),
        user(json!(
            "<local-command-stdout>Compacted (ctrl+o to see full summary)</local-command-stdout>"
        )),
        user(json!(
            "<local-command-caveat>Caveat: the messages below were generated by the user</local-command-caveat>"
        )),
        user(json!([{"type":"text","text":"[Request interrupted by user]"}])),
        json!({"type":"user","isCompactSummary":true,"message":{"role":"user","content":"This session is being continued"}}),
    ];
    let text: String = lines.iter().map(|l| l.to_string() + "\n").collect();
    assert_eq!(
        transcript_events(&text),
        vec![
            Past::you("look at\nthis"),
            Past::you("/compact"),
            Past::Event(Event::Notice(
                "Compacted (ctrl+o to see full summary)".into()
            )),
            Past::Event(Event::Notice("Stopped".into())),
        ]
    );
}

/// Review fix (Minor 1): only "no such conversation" makes a failed resume a new one.
#[test]
fn an_unknown_conversation_is_told_by_what_claude_said() {
    assert!(
        CLAUDE.unknown_conversation(include_str!("../fixtures/claude-bad-resume.jsonl.stderr"))
    );
    assert!(!CLAUDE.unknown_conversation("Invalid API key · Please run /login"));
    assert!(!CLAUDE.unknown_conversation(""));
}

#[test]
fn transcript_path_mangles_the_cwd() {
    assert_eq!(
        transcript_path(
            Path::new("/Users/me"),
            Path::new("/Users/me/k.p/app"),
            "id1"
        ),
        PathBuf::from("/Users/me/.claude/projects/-Users-me-k-p-app/id1.jsonl")
    );
}

#[test]
fn a_missing_transcript_is_no_history() {
    let start = Start {
        tools: None,
        env: Vec::new(),
        cwd: PathBuf::from("/nonexistent/fuxx-test"),
        resume: Some("no-such-id".into()),
        new_id: None,
        mode: None,
        extra_args: Vec::new(),
        model: None,
        effort: None,
        branch: None,
    };
    // A made-up home (never the real one: a miss looks under every folder's entry).
    let home = scratch_home("missing");
    assert!(history_in(&home, &start).is_empty());
    let fresh = Start {
        resume: None,
        ..start
    };
    assert!(history_in(&home, &fresh).is_empty());
    let _ = std::fs::remove_dir_all(&home);
}

/// An edit's diff is one hunk `diff_view::parse_diff` reads (it needs `@@ -a +c @@`).
#[test]
fn an_edit_diff_parses_as_a_hunk() {
    let ev = decode_all(&CLAUDE, include_str!("../fixtures/claude-tools.jsonl"));
    let unified = ev
        .iter()
        .find_map(|e| match e {
            Event::ToolStarted {
                detail: Some(ToolDetail::Diff { unified, .. }),
                ..
            } => Some(unified.clone()),
            _ => None,
        })
        .expect("an Edit");
    let parsed = fuxx_text::diff::rows::parse_diff(&unified);
    use fuxx_text::diff::rows::RowKind;
    let kinds: Vec<RowKind> = parsed.rows.iter().map(|r| r.kind).collect();
    assert_eq!(kinds, [RowKind::Removed, RowKind::Added], "{unified}");
    assert_eq!(parsed.text, "alpha\nbeta");
}

#[test]
fn send_and_interrupt_encode() {
    let mut t = CLAUDE.translator();
    let out = t.encode(&Action::Send {
        text: "hi".into(),
        images: Vec::new(),
        id: None,
        files: Vec::new(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(
        v,
        json!({"type":"user","message":{"role":"user","content":"hi"}})
    );
    let out = t.encode(&Action::Interrupt);
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["type"], "control_request");
    assert_eq!(v["request"]["subtype"], "interrupt");
}

#[test]
fn base64_vectors() {
    // RFC 4648's test vectors, and the empty input.
    for (plain, coded) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(plain.as_bytes()), coded, "{plain:?}");
    }
    assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+", "the + and / digits");
}

#[test]
fn claudes_image_limit_is_5_mb_after_base64() {
    // Anthropic's vision docs: the per-image 5 MB limit is on the base64-encoded image.
    assert_eq!(
        CLAUDE.image_limit(),
        crate::providers::ImageLimit::Encoded(5 * 1024 * 1024)
    );
}

#[test]
fn a_send_with_an_image_is_a_content_array() {
    assert!(CLAUDE.sends_images());
    let mut t = CLAUDE.translator();
    let picture = Picture::new("image/png", b"foo".to_vec());
    let out = t.encode(&Action::Send {
        text: "what colour".into(),
        images: vec![picture.clone(), picture],
        id: None,
        files: Vec::new(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    let image =
        json!({"type":"image","source":{"type":"base64","media_type":"image/png","data":"Zm9v"}});
    assert_eq!(
        v,
        json!({"type":"user","message":{"role":"user","content":[
                image.clone(), image, {"type":"text","text":"what colour"}]}})
    );
    // An image alone has no (empty) text block: the API refuses one.
    let out = t.encode(&Action::Send {
        text: String::new(),
        images: vec![Picture::new("image/png", b"foo".to_vec())],
        id: None,
        files: Vec::new(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["message"]["content"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_pasted_images_marker_goes_just_before_it() {
    let picture = Picture {
        label: Some(Arc::from("[Image #1]")),
        ..Picture::new("image/png", b"x".to_vec())
    };
    let out = CLAUDE.translator().encode(&Action::Send {
        text: "what is in [Image #1]?".into(),
        images: vec![picture],
        id: None,
        files: Vec::new(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    let blocks = v["message"]["content"].as_array().unwrap();
    assert_eq!(blocks[0], json!({"type": "text", "text": "[Image #1]"}));
    assert_eq!(blocks[1]["type"], "image");
    assert_eq!(
        blocks[2],
        json!({"type": "text", "text": "what is in [Image #1]?"})
    );
}

#[test]
fn encode_uses_the_pictures_data_as_it_is() {
    // The base64 is made once, off the UI thread, when the picture is built; `encode`
    // (on the UI thread) only copies it.
    let picture = Picture {
        media_type: "image/png",
        bytes: Arc::from(&b"foo"[..]),
        data: Arc::from("VERBATIM"),
        label: None,
    };
    let out = CLAUDE.translator().encode(&Action::Send {
        text: String::new(),
        images: vec![picture],
        id: None,
        files: Vec::new(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["message"]["content"][0]["source"]["data"], "VERBATIM");
    assert_eq!(
        Picture::new("image/png", b"foo".to_vec()).data.as_ref(),
        "Zm9v"
    );
}

#[test]
fn a_send_without_images_is_as_before() {
    let mut t = CLAUDE.translator();
    let out = t.encode(&Action::Send {
        text: "hi".into(),
        images: Vec::new(),
        id: None,
        files: Vec::new(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["message"]["content"], "hi", "a plain string, not blocks");
    assert!(
        !crate::providers::agy::AGY.sends_images(),
        "agy gets a path"
    );
}

#[test]
fn decode_ignores_unknown_and_garbage() {
    let mut t = CLAUDE.translator();
    assert!(t.decode("not json").is_empty());
    assert!(t.decode("").is_empty());
    assert!(t.decode(r#"{"type":"brand_new_thing"}"#).is_empty());
    assert!(t.decode(r#"{"type":"assistant"}"#).is_empty());
    assert!(
        t.decode(r#"{"type":"system","subtype":"status"}"#)
            .is_empty()
    );
    assert!(t.decode(r#"{"type":"rate_limit_event"}"#).is_empty());
}

#[test]
fn thinking_and_json_deltas_are_silent() {
    let mut t = CLAUDE.translator();
    for d in [
        json!({"type":"thinking_delta","thinking":"hm"}),
        json!({"type":"signature_delta","signature":""}),
        json!({"type":"input_json_delta","partial_json":"{"}),
    ] {
        let line = json!({"type":"stream_event","api_message_id":"msg_1",
                "event":{"type":"content_block_delta","index":0,"delta":d}})
        .to_string();
        assert!(t.decode(&line).is_empty());
    }
    let line = json!({"type":"assistant","message":{"id":"m","content":[
            {"type":"thinking","thinking":"x","signature":""}]}})
    .to_string();
    assert!(t.decode(&line).is_empty());
}

#[test]
fn a_failing_hook_is_a_notice_and_a_clean_one_is_silent() {
    let mut t = CLAUDE.translator();
    let bad = json!({"type":"system","subtype":"hook_response","hook_name":"PreToolUse:Bash",
            "exit_code":2,"stderr":"blocked by policy","output":"","outcome":"error"})
    .to_string();
    let ev = t.decode(&bad);
    assert!(
        matches!(&ev[..], [Event::Notice(m)] if m.contains("PreToolUse:Bash") && m.contains("blocked by policy"))
    );
    let ok = decode_all(&CLAUDE, include_str!("../fixtures/claude-text.jsonl"));
    assert!(!ok.iter().any(|e| matches!(e, Event::Notice(_))));
}

#[test]
fn permission_denied_is_a_notice() {
    // Synthetic: no fixture has `system/permission_denied` (the field name is a guess).
    let line = json!({"type":"system","subtype":"permission_denied","message":"Bash was denied"})
        .to_string();
    assert_eq!(
        CLAUDE.translator().decode(&line),
        vec![Event::Notice("Bash was denied".into())]
    );
}

#[test]
fn resume_failure_maps_to_an_error() {
    let ev = decode_all(&CLAUDE, include_str!("../fixtures/claude-bad-resume.jsonl"));
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::Error(m) if m.contains("No conversation found")
    )));
    assert!(matches!(ev.last(), Some(Event::TurnDone { ok: false, .. })));
}

#[test]
fn a_stop_is_a_notice_not_a_diagnostic() {
    let ev = decode_all(
        &CLAUDE,
        include_str!("../fixtures/claude-interrupt-text.jsonl"),
    );
    assert!(ev.contains(&Event::Notice("Stopped".into())));
    assert!(!ev.iter().any(|e| matches!(e, Event::Error(_))));
    assert!(!format!("{ev:?}").contains("ede_diagnostic"));
    assert!(matches!(
        ev.last(),
        Some(Event::TurnDone {
            ok: false,
            message: None
        })
    ));
}

/// Synthetic: no fixture has a failed turn without text (e.g. max turns).
#[test]
fn a_failure_without_text_falls_back_to_the_subtype() {
    let line = json!({"type":"result","subtype":"error_max_turns","is_error":true,
            "result":null,"terminal_reason":"max_turns","total_cost_usd":0.1})
    .to_string();
    let ev = CLAUDE.translator().decode(&line);
    assert!(matches!(
        ev.last(),
        Some(Event::TurnDone { ok: false, message: Some(m) }) if m == "error_max_turns"
    ));
}

/// Synthetic: a two-model `result` (the fixtures have one model each).
#[test]
fn context_uses_the_session_models_window() {
    let init = json!({"type":"system","subtype":"init","session_id":"s","model":"big"}).to_string();
    let result = json!({"type":"result","subtype":"success","is_error":false,"result":"ok",
            "modelUsage":{"small":{"contextWindow":200000},"big":{"contextWindow":1000000}},
            "usage":{"iterations":[{"input_tokens":100000}]}})
    .to_string();
    let pct = |t: &mut Box<dyn Translator>| {
        t.decode(&result).into_iter().find_map(|e| match e {
            Event::Usage { context_pct, .. } => context_pct,
            _ => None,
        })
    };
    let mut t = CLAUDE.translator();
    t.decode(&init);
    assert_eq!(pct(&mut t), Some(10)); // 100k of big's 1M, not small's 200k
    // Without init: the largest window.
    assert_eq!(pct(&mut CLAUDE.translator()), Some(10));
    // Init names the small one: 100k of 200k.
    let mut t = CLAUDE.translator();
    t.decode(&init.replace("big", "small"));
    assert_eq!(pct(&mut t), Some(50));
}

/// Recorded with Claude Code 2.1.330 (`/clear` in stream-json): a `conversation_reset` line,
/// then hooks and a new `system/init` under a new session id. The reset empties the tab.
#[test]
fn a_conversation_reset_clears_the_tab() {
    let line = json!({"type":"conversation_reset","session_id":"s1"}).to_string();
    assert_eq!(CLAUDE.translator().decode(&line), vec![Event::Cleared]);
}

/// The context share an `assistant` line reports (`None` when it reports none).
fn live_pct(t: &mut Box<dyn Translator>, line: &str) -> Option<u8> {
    t.decode(line).into_iter().find_map(|e| match e {
        Event::Usage {
            context_pct,
            cost_usd: None,
        } => context_pct,
        _ => None,
    })
}

/// A main-thread `assistant` line for `model` with these input-side token counts.
fn assistant_usage(model: &str, parent: Option<&str>, input: u64, read: u64, made: u64) -> String {
    json!({"type":"assistant","parent_tool_use_id":parent,"message":{"id":"m","model":model,
            "content":[{"type":"text","text":"hi"}],
            "usage":{"input_tokens":input,"cache_read_input_tokens":read,
                "cache_creation_input_tokens":made,"output_tokens":5}}})
    .to_string()
}

/// A finished turn that sizes `model`'s context window.
fn sized(model: &str, window: u64) -> String {
    json!({"type":"result","subtype":"success","is_error":false,"result":"ok",
            "modelUsage":{model:{"contextWindow":window}},
            "usage":{"iterations":[{"input_tokens":1}]}})
    .to_string()
}

/// Synthetic: the context moves with each model call, not only when the turn ends.
#[test]
fn context_is_live_once_the_window_is_known() {
    let mut t = CLAUDE.translator();
    let init = json!({"type":"system","subtype":"init","session_id":"s","model":"live-a"});
    t.decode(&init.to_string());
    // Before any turn has sized the window: nothing to measure against.
    assert_eq!(
        live_pct(&mut t, &assistant_usage("live-a", None, 2, 30_000, 10_000)),
        None
    );
    t.decode(&sized("live-a", 200_000));
    // 2 + 30k + 10k of 200k: 20 %, with no cost (that comes with the turn's end).
    assert_eq!(
        live_pct(&mut t, &assistant_usage("live-a", None, 2, 30_000, 10_000)),
        Some(20)
    );
    assert_eq!(
        live_pct(&mut t, &assistant_usage("live-a", None, 2, 60_000, 0)),
        Some(30)
    );
}

/// Synthetic: a sub-agent's calls run in their own context; they don't move the meter.
#[test]
fn subagent_calls_leave_the_context_alone() {
    let mut t = CLAUDE.translator();
    let init = json!({"type":"system","subtype":"init","session_id":"s","model":"live-b"});
    t.decode(&init.to_string());
    t.decode(&sized("live-b", 100_000));
    let line = assistant_usage("live-b", Some("toolu_p"), 2, 50_000, 0);
    assert_eq!(live_pct(&mut t, &line), None);
}

/// Synthetic: a model's window, once learned, holds for every tab running it.
#[test]
fn another_tab_on_the_same_model_is_live_from_its_first_call() {
    let mut first = CLAUDE.translator();
    let init = json!({"type":"system","subtype":"init","session_id":"s","model":"live-c"});
    first.decode(&init.to_string());
    first.decode(&sized("live-c", 1_000_000));
    let mut second = CLAUDE.translator();
    second.decode(&init.to_string());
    assert_eq!(
        live_pct(&mut second, &assistant_usage("live-c", None, 0, 250_000, 0)),
        Some(25)
    );
}

/// What was learned for every tab can be forgotten (each screenshot scene starts from nothing,
/// whatever ran before it in the process).
#[test]
fn forgetting_what_was_learned_starts_every_tab_over() {
    let mut first = CLAUDE.translator();
    let init = json!({"type":"system","subtype":"init","session_id":"s","model":"live-d"});
    first.decode(&init.to_string());
    first.decode(&sized("live-d", 1_000_000));
    crate::providers::forget_learned();
    let mut second = CLAUDE.translator();
    second.decode(&init.to_string());
    assert_eq!(
        live_pct(&mut second, &assistant_usage("live-d", None, 0, 250_000, 0)),
        None
    );
}

/// Synthetic: sub-agent lines carry `parent_tool_use_id` on stream and assistant lines.
#[test]
fn subagent_text_keeps_its_parent() {
    let mut t = CLAUDE.translator();
    let delta = json!({"type":"stream_event","parent_tool_use_id":"toolu_p","api_message_id":"m",
            "event":{"type":"content_block_delta","index":0,
                "delta":{"type":"text_delta","text":"hi"}}})
    .to_string();
    let done = json!({"type":"assistant","parent_tool_use_id":"toolu_p","message":{"id":"m",
            "content":[{"type":"text","text":"hi"}]}})
    .to_string();
    assert_eq!(
        t.decode(&delta),
        vec![Event::TextDelta {
            message: "m".into(),
            text: "hi".into(),
            parent: Some("toolu_p".into())
        }]
    );
    assert_eq!(
        t.decode(&done),
        vec![Event::MessageDone {
            message: "m".into(),
            text: "hi".into(),
            parent: Some("toolu_p".into())
        }]
    );
}

#[test]
fn interrupt_fixture_ends_in_a_failed_turn() {
    let ev = decode_all(
        &CLAUDE,
        include_str!("../fixtures/claude-interrupt-text.jsonl"),
    );
    assert!(matches!(ev.last(), Some(Event::TurnDone { ok: false, .. })));
}

#[test]
fn every_fixture_decodes_without_panic() {
    for text in [
        include_str!("../fixtures/claude-queue.jsonl"),
        include_str!("../fixtures/claude-slash.jsonl"),
        include_str!("../fixtures/claude-resume.jsonl"),
        include_str!("../fixtures/claude-permission-always.jsonl"),
    ] {
        let ev = decode_all(&CLAUDE, text);
        assert!(matches!(ev.last(), Some(Event::TurnDone { .. })));
    }
}

#[test]
fn hello_is_the_initialize_request() {
    let mut t = CLAUDE.translator();
    let out = t.hello();
    assert_eq!(out.len(), 1);
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["type"], "control_request");
    assert_eq!(v["request"]["subtype"], "initialize");
}

#[test]
fn argv_drops_flags_fuxx_owns() {
    let s = Start {
        tools: None,
        env: Vec::new(),
        cwd: "/tmp".into(),
        resume: None,
        new_id: None,
        mode: None,
        extra_args: vec![
            "--model".into(),
            "sonnet".into(),
            "-p".into(),
            "--resume".into(),
            "x".into(),
        ],
        model: None,
        effort: None,
        branch: None,
    };
    let a = CLAUDE.argv(&s);
    assert!(a.ends_with(&["--model".to_string(), "sonnet".to_string()]));
    assert_eq!(a.iter().filter(|w| *w == "-p").count(), 1);
    assert!(!a.contains(&"x".to_string()));
    assert_eq!(a[0], "claude");
    assert!(
        a.windows(2)
            .any(|w| w == ["--permission-prompt-tool", "stdio"])
    );
}

/// The temp-files chore: Claude is asked to use `$TMPDIR` for scratch files.
#[test]
fn argv_appends_the_tmpdir_line() {
    let a = CLAUDE.argv(&Start::default());
    let at: Vec<_> = (0..a.len())
        .filter(|&i| a[i] == "--append-system-prompt")
        .collect();
    assert_eq!(at.len(), 1);
    assert_eq!(a[at[0] + 1], fuxx_base::temp_files::INSTRUCTION);
}

/// Your own appended prompt stays; fuxx's line joins it in the one flag.
#[test]
fn your_appended_prompt_keeps_and_ours_joins() {
    for extra in [
        vec!["--append-system-prompt", "Be brief."],
        vec!["--append-system-prompt=Be brief."],
    ] {
        let extra_args = extra.iter().map(|w| w.to_string()).collect();
        let a = CLAUDE.argv(&Start {
            extra_args,
            ..Start::default()
        });
        let at: Vec<_> = (0..a.len())
            .filter(|&i| a[i].starts_with("--append-system-prompt"))
            .collect();
        assert_eq!(at.len(), 1, "{a:?}");
        assert_eq!(
            a[at[0] + 1],
            "Be brief.\n\nFor scratch files, use $TMPDIR, not /tmp."
        );
    }
}

#[test]
fn argv_drops_every_owned_flag_and_value_and_adds_resume() {
    let s = Start {
        tools: None,
        env: Vec::new(),
        cwd: "/tmp".into(),
        resume: Some("abc".into()),
        new_id: None,
        mode: None,
        extra_args: [
            "--output-format",
            "text",
            "--input-format=text",
            "--print",
            "-c",
            "--continue",
            "-r",
            "zzz",
            "--permission-prompts",
            "none",
            "--permission-prompt-tool",
            "other",
            "--verbose-ish",
            "keep",
        ]
        .map(String::from)
        .to_vec(),
        model: None,
        effort: None,
        branch: None,
    };
    let a = CLAUDE.argv(&s);
    assert!(a.windows(2).any(|w| w == ["--resume", "abc"]));
    for gone in [
        "text",
        "-c",
        "--continue",
        "-r",
        "zzz",
        "none",
        "other",
        "--print",
    ] {
        assert!(
            !a.contains(&gone.to_string()),
            "{gone} should be dropped: {a:?}"
        );
    }
    assert_eq!(a.iter().filter(|w| *w == "--output-format").count(), 1);
    assert_eq!(
        a.iter()
            .filter(|w| *w == "--permission-prompt-tool")
            .count(),
        1
    );
    assert!(a.ends_with(&["--verbose-ish".to_string(), "keep".to_string()]));
}

#[test]
fn a_process_names_its_conversation_only_by_a_session_id() {
    const ID: &str = "0b3c4a5e-1f2d-4e6a-9b8c-7d6e5f4a3b2c";
    let named = |args: &str| CLAUDE.conversation_in_args(args);
    assert_eq!(named(&format!("claude --resume {ID}")).as_deref(), Some(ID));
    assert_eq!(named(&format!("claude -r {ID}")).as_deref(), Some(ID));
    assert_eq!(named(&format!("claude --resume={ID}")).as_deref(), Some(ID));
    assert_eq!(
        named(&format!(
            "claude -p --input-format stream-json --session-id {ID}"
        ))
        .as_deref(),
        Some(ID)
    );
    // A prompt's words, the picker's search, a bare picker, npm's title alone: none.
    assert_eq!(named("claude -c fix the grep -r foo call"), None);
    assert_eq!(named("claude --resume searchterm"), None);
    assert_eq!(named("claude --resume=searchterm"), None);
    assert_eq!(named("claude --resume"), None);
    assert_eq!(named("claude"), None);
    // A prompt word first, the id after it.
    assert_eq!(
        named(&format!("claude -r foo --resume {ID}")).as_deref(),
        Some(ID)
    );
    assert_eq!(CLAUDE.program(), "claude");
}

#[test]
fn the_model_label_is_its_family() {
    assert_eq!(CLAUDE.model_label("claude-opus-5-5"), "opus");
    assert_eq!(CLAUDE.model_label("claude-sonnet-4-5-20250929"), "sonnet");
    assert_eq!(CLAUDE.model_label("gemini-3"), "gemini-3");
}

#[test]
fn classic_argv_resumes_the_conversation() {
    assert_eq!(CLAUDE.classic_argv("abc"), ["claude", "--resume", "abc"]);
}

/// Ruling 40: a new conversation starts under an id fuxx chose (`--session-id`), so `ps`
/// names it from the first moment (a crash's orphan still holds it, R13).
#[test]
fn a_new_conversation_starts_under_the_id_fuxx_chose() {
    let id = CLAUDE
        .fresh_conversation_id()
        .expect("Claude takes a chosen id");
    assert!(uuid_shaped(&id), "{id}");
    assert_ne!(
        CLAUDE.fresh_conversation_id(),
        Some(id.clone()),
        "a new one each time"
    );
    let fresh = Start {
        tools: None,
        env: Vec::new(),
        cwd: "/tmp".into(),
        resume: None,
        new_id: Some(id.clone()),
        mode: None,
        extra_args: ["--session-id", "mine", "--model", "sonnet"]
            .map(String::from)
            .to_vec(),
        model: None,
        effort: None,
        branch: None,
    };
    let a = CLAUDE.argv(&fresh);
    assert!(
        a.windows(2).any(|w| w == ["--session-id", id.as_str()]),
        "{a:?}"
    );
    assert_eq!(
        a.iter().filter(|w| *w == "--session-id").count(),
        1,
        "{a:?}"
    );
    assert!(
        !a.contains(&"mine".to_string()),
        "a preset's own id is dropped: {a:?}"
    );
    assert_eq!(CLAUDE.conversation_in_args(&a.join(" ")), Some(id.clone()));
    // Resuming, the chosen id plays no part.
    let resumed = Start {
        resume: Some("abc".into()),
        ..fresh
    };
    let a = CLAUDE.argv(&resumed);
    assert!(a.windows(2).any(|w| w == ["--resume", "abc"]));
    assert!(!a.contains(&"--session-id".to_string()), "{a:?}");
}

/// Only an id of Claude's shape is ever typed into a shell (the classic view).
#[test]
fn a_conversation_id_is_a_session_id() {
    assert!(CLAUDE.is_conversation_id("0b3c4a5e-1f2d-4e6a-9b8c-7d6e5f4a3b2c"));
    assert!(!CLAUDE.is_conversation_id("abc"));
    assert!(!CLAUDE.is_conversation_id("0b3c4a5e-1f2d-4e6a-9b8c-7d6e5f4a3b2c; rm -rf ~"));
    assert!(!CLAUDE.is_conversation_id(""));
}

const SLASH: &str = include_str!("../fixtures/claude-slash.jsonl");
const INITIALIZE: &str = include_str!("../fixtures/claude-initialize.jsonl");

fn the_answer(text: &str) -> String {
    text.lines()
        .find(|l| l.contains("fuxx-init") && l.contains("control_response"))
        .expect("the initialize answer")
        .to_string()
}

#[test]
fn the_initialize_answer_is_the_catalog() {
    // `claude-slash.jsonl` (its line 9) holds the tab's own answer.
    let c = CLAUDE.read_catalog(&[the_answer(SLASH)]).unwrap();
    let ids: Vec<&str> = c.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["default", "opus", "fable"]);
    let labels: Vec<&str> = c.models.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(labels, ["Default (recommended)", "Opus 5.5", "Fable 5.2"]);
    assert_eq!(c.models[0].resolves_to.as_deref(), Some("claude-opus-5-5"));
    assert_eq!(c.models[1].resolves_to.as_deref(), Some("claude-opus-5-5"));
    for m in &c.models {
        let levels: Vec<&str> = m.efforts.iter().map(|e| e.level.as_str()).collect();
        assert_eq!(levels, ["low", "medium", "high", "xhigh", "max"]);
        assert!(m.efforts.iter().all(|e| e.model_id.is_none()));
    }
    // Task 0's recording of this answer has one skill and one sub-agent (the made-up ones).
    let kinds: Vec<(&str, CommandKind)> = c
        .commands
        .iter()
        .map(|x| (x.name.as_str(), x.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("example-skill", CommandKind::Command),
            ("example-agent", CommandKind::Agent)
        ]
    );
    assert_eq!(c.mode.as_deref(), Some("default"));
    assert!(!c.fallback_models);

    // The start-up probe's own recording: all 14 models, Claude's commands, then its agents.
    let c = CLAUDE.read_catalog(&[the_answer(INITIALIZE)]).unwrap();
    assert_eq!(c.models.len(), 14);
    let haiku = c
        .models
        .iter()
        .find(|m| m.id == "claude-haiku-4-5-20251001");
    assert!(haiku.is_some_and(|m| m.efforts.is_empty()), "no effort");
    assert_eq!(c.commands.len(), 9);
    assert_eq!(c.commands[0].name, "clear");
    assert_eq!(c.commands[0].aliases, ["reset", "new"]);
    assert_eq!(c.commands[0].kind, CommandKind::Command);
    assert_eq!(c.commands[6].name, "Explore");
    assert_eq!(c.commands[6].kind, CommandKind::Agent);
    assert!(c.commands[6].about.starts_with("Fast read-only search"));
}

#[test]
fn the_fallback_list_gives_haiku_no_efforts() {
    let models = CLAUDE.fallback_models();
    let efforts = |id: &str| -> Vec<String> {
        models
            .iter()
            .find(|m| m.id == id)
            .unwrap_or_else(|| panic!("{id} is in the list"))
            .efforts
            .iter()
            .map(|e| e.level.clone())
            .collect()
    };
    assert!(efforts("haiku").is_empty(), "Haiku takes no effort");
    assert_eq!(efforts("opus"), FALLBACK_EFFORTS);
    assert_eq!(efforts("sonnet"), FALLBACK_EFFORTS);
}

#[test]
fn no_models_falls_back_to_the_aliases() {
    let line = json!({"type": "control_response", "response": {"subtype": "success",
            "request_id": "fuxx-init", "response": {"commands": [], "agents": []}}});
    let c = CLAUDE.read_catalog(&[line.to_string()]).unwrap();
    let ids: Vec<&str> = c.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["opus", "sonnet", "haiku", "fable"]);
    assert!(c.fallback_models);
    assert_eq!(c.models, CLAUDE.fallback_models());
    // An output without the answer line is no catalog.
    let other = r#"{"type":"system","subtype":"hook_started"}"#;
    assert!(CLAUDE.read_catalog(&[other.to_string()]).is_err());
    assert!(CLAUDE.read_catalog(&[]).is_err());
}

#[test]
fn the_tabs_own_initialize_answer_is_a_catalog_event() {
    let ev = decode_all(&CLAUDE, SLASH);
    let catalogs: Vec<&Catalog> = ev
        .iter()
        .filter_map(|e| match e {
            Event::Catalog(c) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(catalogs.len(), 1);
    assert_eq!(catalogs[0].models.len(), 3);
    let skills = ev.iter().find_map(|e| match e {
        Event::Skills(s) => Some(s),
        _ => None,
    });
    assert_eq!(skills.map(|s| s[0].as_str()), Some("example-skill"));
}

#[test]
fn claude_catalog_comes_with_its_start() {
    assert!(CLAUDE.catalog_on_start());
    assert!(!crate::providers::agy::AGY.catalog_on_start());
    // Its probe is the stream-json process without a conversation, asked `initialize`.
    let probes = CLAUDE.catalog_probes();
    assert_eq!(probes.len(), 1);
    let p = &probes[0];
    assert_eq!(p.argv[0], "claude");
    assert!(
        !p.argv
            .iter()
            .any(|w| w == "--resume" || w == "--session-id")
    );
    assert_eq!(p.stdin.len(), 1);
    assert!(p.stdin[0].contains(r#""subtype":"initialize""#));
    let until = p.until.expect("it keeps running until answered");
    assert!(until(&the_answer(SLASH)));
    assert!(!until(r#"{"type":"system","subtype":"init"}"#));
}

#[test]
fn claude_modes_are_its_four() {
    let i = CLAUDE.info();
    let ids: Vec<&str> = i.modes.iter().map(|m| m.id).collect();
    assert_eq!(ids, ["default", "acceptEdits", "plan", "auto"]);
    let labels: Vec<&str> = i.modes.iter().map(|m| m.label).collect();
    assert_eq!(labels, ["Ask before edits", "Accept edits", "Plan", "Auto"]);
    assert!(i.modes.iter().all(|m| !m.about.is_empty()));
    assert_eq!(i.default_mode, Some("auto"), "the user's call: Auto");
}

// ---- Prompt suggestions (a chore after M11ar) ----

const SUGGESTION: &str = include_str!("../fixtures/claude-prompt-suggestion.jsonl");

/// Claude's `prompt_suggestion` lines, after each turn's `result`, are the main
/// conversation's suggestions (their `uuid` and `session_id` ignored).
#[test]
fn prompt_suggestion_decodes_to_a_suggestion() {
    let suggestions: Vec<String> = decode_all(&CLAUDE, SUGGESTION)
        .into_iter()
        .filter_map(|e| match e {
            Event::Suggestion(s) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(
        suggestions,
        ["go ahead and create it", "and the third step?"]
    );
    let mut t = CLAUDE.translator();
    let padded = json!({"type": "prompt_suggestion", "suggestion": "  run the tests \n"});
    assert_eq!(
        t.decode(&padded.to_string()),
        [Event::Suggestion("run the tests".into())]
    );
}

#[test]
fn a_blank_suggestion_is_nothing() {
    let mut t = CLAUDE.translator();
    for line in [
        json!({"type": "prompt_suggestion", "suggestion": "   "}),
        json!({"type": "prompt_suggestion", "suggestion": ""}),
        json!({"type": "prompt_suggestion"}),
        json!({"type": "prompt_suggestion", "suggestion": 4}),
    ] {
        assert!(t.decode(&line.to_string()).is_empty(), "{line}");
    }
}

/// Claude is asked for suggestions by a flag, and sends them only with its env var set.
#[test]
fn claude_asks_for_suggestions_by_flag_and_env() {
    assert_eq!(CLAUDE.suggestion_flags(), ["--prompt-suggestions", "true"]);
    let suggest = (
        "CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION".to_string(),
        "1".to_string(),
    );
    assert!(CLAUDE.process_env(true).contains(&suggest));
    assert!(!CLAUDE.process_env(false).contains(&suggest));
}

#[test]
fn argv_passes_the_auto_mode() {
    let s = Start {
        tools: None,
        env: Vec::new(),
        cwd: "/tmp".into(),
        resume: None,
        new_id: None,
        mode: Some("auto".into()),
        model: None,
        effort: None,
        extra_args: vec![],
        branch: None,
    };
    let a = CLAUDE.argv(&s);
    assert!(
        a.windows(2).any(|w| w == ["--permission-mode", "auto"]),
        "{a:?}"
    );
}

#[test]
fn argv_passes_model_effort_and_mode_only_when_chosen() {
    let mut s = Start {
        tools: None,
        env: Vec::new(),
        cwd: "/tmp".into(),
        resume: None,
        new_id: None,
        mode: None,
        model: None,
        effort: None,
        extra_args: vec!["--model".into(), "x".into()],
        branch: None,
    };
    let a = CLAUDE.argv(&s);
    for flag in ["--effort", "--permission-mode"] {
        assert!(!a.iter().any(|w| w == flag), "{flag}: {a:?}");
    }
    assert!(
        a.ends_with(&["--model".to_string(), "x".to_string()]),
        "{a:?}"
    );
    s.model = Some("sonnet".into());
    s.effort = Some("low".into());
    s.mode = Some("plan".into());
    let a = CLAUDE.argv(&s);
    for pair in [
        ["--model", "sonnet"],
        ["--effort", "low"],
        ["--permission-mode", "plan"],
    ] {
        assert_eq!(
            a.windows(2).filter(|w| *w == pair).count(),
            1,
            "{pair:?}: {a:?}"
        );
    }
    assert!(
        !a.contains(&"x".to_string()),
        "the preset's --model is dropped: {a:?}"
    );
}

const USAGE: &str = include_str!("../fixtures/claude-usage.json");

fn usage_json(result: &str) -> String {
    json!({"type": "result", "result": result}).to_string()
}

fn read(name: &str, left_pct: u8, resets: &str) -> UsageLimit {
    UsageLimit::Read {
        name: name.into(),
        left_pct,
        resets: Some(Reset::Words(resets.into())),
    }
}

#[test]
fn usage_lines_read_as_percent_left() {
    let text = "Current session: 0% used · resets Nov 17 at 8:09pm (UTC)\n\
            Current week (all models): 37% used · resets Nov 22 at 9:59pm (UTC)";
    let groups = CLAUDE.read_usage(&usage_json(text)).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "");
    assert_eq!(groups[0].about, None);
    assert_eq!(
        groups[0].limits,
        [
            read("Current session", 100, "Nov 17 at 8:09pm"),
            read("Current week (all models)", 63, "Nov 22 at 9:59pm"),
        ]
    );
    let fixture = CLAUDE.read_usage(USAGE).unwrap();
    let limits = &fixture[0].limits;
    assert!(limits.iter().any(|l| matches!(l, UsageLimit::Read { .. })));
    assert!(limits.contains(&read("Current week (Fable)", 100, "Nov 22 at 10pm")));
}

#[test]
fn an_unreadable_usage_line_is_kept_as_text() {
    let groups = CLAUDE
        .read_usage(&usage_json(
            "Extra usage: off\n\n  \nCurrent session: 5% used",
        ))
        .unwrap();
    assert_eq!(
        groups[0].limits,
        [
            UsageLimit::Text("Extra usage: off".into()),
            UsageLimit::Read {
                name: "Current session".into(),
                left_pct: 95,
                resets: None
            },
        ]
    );
}

#[test]
fn usage_drops_the_header_and_the_explanations_but_keeps_a_limit_it_cannot_read() {
    let text = "You are currently using your subscription to power your Claude Code usage\n\n\
            Current session: 13% used \u{b7} resets Nov 17 at 8:10pm (UTC)\n\
            Extra usage: off\n\
            Current week: unavailable\n\
            What's contributing to your usage?\n\
            Most of it came from long sessions with a lot of context.";
    let limits = &CLAUDE.read_usage(&usage_json(text)).unwrap()[0].limits;
    assert_eq!(
        limits,
        &[
            read("Current session", 87, "Nov 17 at 8:10pm"),
            UsageLimit::Text("Extra usage: off".into()),
            UsageLimit::Text("Current week: unavailable".into()),
        ]
    );
    let fixture = CLAUDE.read_usage(USAGE).unwrap();
    assert!(
        fixture[0]
            .limits
            .iter()
            .all(|l| matches!(l, UsageLimit::Read { .. })),
        "the fixture's header is no limit: {:?}",
        fixture[0].limits
    );
}

#[test]
fn garbage_usage_is_an_error() {
    assert_eq!(
        CLAUDE.read_usage("not json"),
        Err("Couldn't read usage".into())
    );
    assert!(CLAUDE.read_usage(r#"{"type":"result"}"#).is_err());
    assert!(CLAUDE.read_usage("").is_err());
}

#[test]
fn claude_usage_runs_without_a_conversation_or_a_transcript() {
    let p = CLAUDE.usage_probe().expect("claude has /usage");
    assert_eq!(
        p.argv,
        [
            "claude",
            "-p",
            "/usage",
            "--output-format",
            "json",
            "--no-session-persistence"
        ]
    );
    assert!(p.stdin.is_empty() && p.until.is_none());
}

#[test]
fn rate_limit_events_become_rate_limits() {
    let limits: Vec<RateLimit> = decode_all(&CLAUDE, SLASH)
        .into_iter()
        .filter_map(|e| match e {
            Event::RateLimit(r) => Some(r),
            _ => None,
        })
        .collect();
    // M11ap: each line's own window, then the others it carries (`unifiedWindows`), each
    // with how much is used — live usage while Claude works, no `/usage` needed.
    let limit = |name: &str, state, resets_at, used| RateLimit {
        limit: String::from(name),
        state,
        resets_at: Some(resets_at),
        used_pct: Some(used),
    };
    let (week, session) = ("Current week (all models)", "Current session");
    assert_eq!(
        limits,
        [
            limit(week, LimitState::Close, 1794754800, 78),
            limit(session, LimitState::Fine, 1794535800, 90),
            limit(session, LimitState::Close, 1794535800, 90),
            limit(week, LimitState::Close, 1794754800, 78),
        ]
    );
}

/// The review's finding 1: an ordinary ("allowed") line has no top-level `utilization`;
/// its own window's use is in `unifiedWindows` — the live session must still come through.
#[test]
fn an_allowed_line_takes_its_own_windows_use_from_unified_windows() {
    let line = json!({"type": "rate_limit_event", "rate_limit_info": {
            "status": "allowed", "resetsAt": 1794921000, "rateLimitType": "five_hour",
            "unifiedWindows": {
                "five_hour": {"utilization": 0.12, "resetsAt": 1794921000, "status": "allowed"},
                "seven_day": {"utilization": 0.39, "resetsAt": 1795359600, "status": "allowed"}}}})
    .to_string();
    let used: Vec<(String, Option<u8>)> = CLAUDE
        .translator()
        .decode(&line)
        .into_iter()
        .filter_map(|e| match e {
            Event::RateLimit(r) => Some((r.limit, r.used_pct)),
            _ => None,
        })
        .collect();
    assert_eq!(
        used,
        [
            ("Current session".to_string(), Some(12)),
            ("Current week (all models)".to_string(), Some(39)),
        ]
    );
}

#[test]
fn a_rate_limit_status_maps_to_a_state_and_unknown_types_keep_their_name() {
    let one = |status: &str, kind: &str| {
        let line = json!({"type": "rate_limit_event",
                "rate_limit_info": {"status": status, "rateLimitType": kind}})
        .to_string();
        CLAUDE.translator().decode(&line)
    };
    let state = |ev: Vec<Event>| match ev.as_slice() {
        [Event::RateLimit(r)] => (r.limit.clone(), r.state, r.resets_at),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        state(one("allowed", "five_hour")),
        ("Current session".into(), LimitState::Fine, None)
    );
    assert_eq!(
        state(one("rejected", "opus_week")),
        ("opus_week".into(), LimitState::Reached, None)
    );
    assert!(one("brand_new", "five_hour").is_empty());
}

/// The `Applied` events among `events`.
fn applied(events: Vec<Event>) -> Vec<(ChangeKind, String, bool)> {
    events
        .into_iter()
        .filter_map(|e| match e {
            Event::Applied { kind, value, ok } => Some((kind, value, ok)),
            _ => None,
        })
        .collect()
}

/// `text` with each recorded request id the recorder chose turned into the one fuxx writes.
fn renamed(text: &str, ids: &[(&str, &str)]) -> String {
    ids.iter().fold(text.to_string(), |t, (from, to)| {
        t.replace(&format!("\"{from}\""), &format!("\"{to}\""))
    })
}

#[test]
fn set_requests_encode_as_recorded() {
    let mut t = CLAUDE.translator();
    let lines = |t: &mut Box<dyn Translator>, a: Action| -> Vec<Value> {
        t.encode(&a)
            .iter()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    };
    let request = |id: &str, request: Value| json!({"type": "control_request", "request_id": id, "request": request});
    assert_eq!(
        lines(
            &mut t,
            Action::SetModel {
                model: "sonnet".into()
            }
        ),
        [request(
            "fuxx-set-1",
            json!({"subtype": "set_model", "model": "sonnet"})
        )]
    );
    // The effort, then `get_settings` to read it back (its answer has no body).
    assert_eq!(
        lines(
            &mut t,
            Action::SetEffort {
                effort: "low".into()
            }
        ),
        [
            request(
                "fuxx-set-2",
                json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": "low"}})
            ),
            request("fuxx-set-3", json!({"subtype": "get_settings"})),
        ]
    );
    assert_eq!(
        lines(
            &mut t,
            Action::SetMode {
                mode: "plan".into()
            }
        ),
        [request(
            "fuxx-set-4",
            json!({"subtype": "set_permission_mode", "mode": "plan"})
        )]
    );
}

#[test]
fn set_answers_decode_to_applied() {
    use ChangeKind::*;
    let mut t = CLAUDE.translator();
    t.encode(&Action::SetModel {
        model: "sonnet".into(),
    });
    t.encode(&Action::SetModel {
        model: "opus".into(),
    });
    let text = include_str!("../fixtures/claude-set-model.jsonl");
    let events = text.lines().flat_map(|l| t.decode(l)).collect();
    assert_eq!(
        applied(events),
        [
            (Model, "claude-sonnet-5-5".to_string(), true),
            (Model, "claude-opus-5-5".to_string(), true),
        ],
        "the resolved ids, before the first message and mid-conversation"
    );

    let mut t = CLAUDE.translator();
    t.encode(&Action::SetEffort {
        effort: "low".into(),
    });
    t.encode(&Action::SetEffort {
        effort: "medium".into(),
    });
    let text = renamed(
        include_str!("../fixtures/claude-set-effort.jsonl"),
        &[
            ("fuxx-effort-1", "fuxx-set-1"),
            ("fuxx-settings-2", "fuxx-set-2"),
            ("fuxx-effort-2", "fuxx-set-3"),
            ("fuxx-settings-4", "fuxx-set-4"),
        ],
    );
    let events = text.lines().flat_map(|l| t.decode(l)).collect();
    assert_eq!(
        applied(events),
        [
            (Effort, "low".to_string(), true),
            (Effort, "medium".to_string(), true),
        ],
        "read back by get_settings; the recorder's other reads are not fuxx's"
    );

    let mut t = CLAUDE.translator();
    t.encode(&Action::SetMode {
        mode: "plan".into(),
    });
    t.encode(&Action::SetMode {
        mode: "acceptEdits".into(),
    });
    let text = renamed(
        include_str!("../fixtures/claude-set-mode.jsonl"),
        &[("fuxx-mode-1", "fuxx-set-1"), ("fuxx-mode-2", "fuxx-set-2")],
    );
    let events = text.lines().flat_map(|l| t.decode(l)).collect();
    assert_eq!(
        applied(events),
        [
            (Mode, "plan".to_string(), true),
            (Mode, "acceptEdits".to_string(), true),
        ]
    );
}

/// Chore 27 (`claude-mode-mid-turn.jsonl`, Claude Code 2.1.331): Auto asked while the turn
/// runs (at its first prompt) is answered and reported at once, before the turn ends, and
/// the turn's next Write asks nothing. So Claude takes a mode change mid-turn.
#[test]
fn a_mode_asked_mid_turn_takes_before_the_turn_ends() {
    assert!(CLAUDE.mode_mid_turn());
    let mut t = CLAUDE.translator();
    t.encode(&Action::SetMode {
        mode: "auto".into(),
    });
    let text = renamed(
        include_str!("../fixtures/claude-mode-mid-turn.jsonl"),
        &[("fuxx-mode-1", "fuxx-set-1")],
    );
    let events: Vec<Event> = text.lines().flat_map(|l| t.decode(l)).collect();
    let at = |want: &dyn Fn(&Event) -> bool| events.iter().position(want).unwrap();
    let applied = at(
        &|e| matches!(e, Event::Applied { kind: ChangeKind::Mode, value, ok: true } if value == "auto"),
    );
    let reported = at(&|e| matches!(e, Event::Mode(m) if m == "auto"));
    let done = at(&|e| matches!(e, Event::TurnDone { .. }));
    assert!(applied < done && reported < done, "inside the turn");
    let prompts = events
        .iter()
        .filter(|e| matches!(e, Event::Permission { .. }))
        .count();
    assert_eq!(prompts, 1, "only the Write before the switch asked");
}

#[test]
fn the_mode_claude_reports_decodes_to_a_mode_event() {
    // `system/status` and `system/init` carry the mode Claude runs in, also when it changes
    // it itself (a plan approved leaves plan mode), R9.
    let mut t = CLAUDE.translator();
    let modes: Vec<String> = include_str!("../fixtures/claude-set-mode.jsonl")
        .lines()
        .flat_map(|l| t.decode(l))
        .filter_map(|e| match e {
            Event::Mode(mode) => Some(mode),
            _ => None,
        })
        .collect();
    assert_eq!(modes, ["plan", "plan", "acceptEdits", "acceptEdits"]);
    let status = json!({"type":"system","subtype":"status","status":null,
            "permissionMode":"default"})
    .to_string();
    assert_eq!(t.decode(&status), [Event::Mode("default".into())]);
}

#[test]
fn a_refused_set_decodes_to_not_applied() {
    use ChangeKind::*;
    let error = |id: &str, why: &str| {
        json!({"type": "control_response",
                "response": {"subtype": "error", "request_id": id, "error": why}})
        .to_string()
    };
    let mut t = CLAUDE.translator();
    t.encode(&Action::SetModel {
        model: "nope".into(),
    });
    assert_eq!(
        applied(t.decode(&error("fuxx-set-1", "Unknown model: nope"))),
        [(Model, "Unknown model: nope".to_string(), false)]
    );
    // A refused effort: its read-back then says nothing.
    t.encode(&Action::SetEffort {
        effort: "max".into(),
    });
    assert_eq!(
        applied(t.decode(&error("fuxx-set-2", "Not supported"))),
        [(Effort, "Not supported".to_string(), false)]
    );
    let read_back = json!({"type": "control_response", "response": {"subtype": "success",
            "request_id": "fuxx-set-3", "response": {"applied": {"effort": "high"}}}})
    .to_string();
    assert!(applied(t.decode(&read_back)).is_empty());
    // An answer to nothing fuxx asked is no change.
    assert!(applied(t.decode(&error("fuxx-set-9", "?"))).is_empty());
    let other = json!({"type": "control_response", "response": {"subtype": "success",
            "request_id": "fuxx-set-9", "response": {"model": "x"}}})
    .to_string();
    assert!(applied(t.decode(&other)).is_empty());
}

/// A live switch to another model: the context is measured against the new model's window.
#[test]
fn a_switched_model_sizes_the_context() {
    let init = json!({"type":"system","subtype":"init","session_id":"s","model":"big"}).to_string();
    let result = json!({"type":"result","subtype":"success","is_error":false,"result":"ok",
            "modelUsage":{"small":{"contextWindow":200000},"big":{"contextWindow":1000000}},
            "usage":{"iterations":[{"input_tokens":100000}]}})
    .to_string();
    let mut t = CLAUDE.translator();
    t.decode(&init);
    t.encode(&Action::SetModel {
        model: "small-alias".into(),
    });
    let answer = json!({"type": "control_response", "response": {"subtype": "success",
            "request_id": "fuxx-set-1", "response": {"model": "small"}}})
    .to_string();
    t.decode(&answer);
    let pct = t.decode(&result).into_iter().find_map(|e| match e {
        Event::Usage { context_pct, .. } => context_pct,
        _ => None,
    });
    assert_eq!(pct, Some(50), "100k of small's 200k, not big's 1M");
}

#[test]
fn claude_applies_per_task_0() {
    assert_eq!(CLAUDE.applies(ChangeKind::Model), Applies::Live);
    assert_eq!(CLAUDE.applies(ChangeKind::Effort), Applies::Live);
    assert_eq!(CLAUDE.applies(ChangeKind::Mode), Applies::Live);
    assert_eq!(CLAUDE.applies(ChangeKind::Folder), Applies::Restart);
}

#[test]
fn claude_json_projects_are_its_project_keys() {
    let text = json!({
        "numStartups": 3,
        "projects": {
            "/tmp/fx/code/my-app": {"allowedTools": []},
            "/tmp/fx/code/scratch": {}
        }
    })
    .to_string();
    let mut found = claude_json_projects(&text);
    found.sort();
    assert_eq!(
        found,
        ["/tmp/fx/code/my-app", "/tmp/fx/code/scratch"].map(PathBuf::from)
    );
    assert!(claude_json_projects("not json").is_empty());
    assert!(claude_json_projects(r#"{"projects": []}"#).is_empty());
    assert!(claude_json_projects("{}").is_empty());
    // Read from the home given (a made-up one); a missing file is none.
    let home = scratch_home("known");
    std::fs::write(home.join(".claude.json"), &text).unwrap();
    assert_eq!(CLAUDE.known_folders(&home).len(), 2);
    std::fs::remove_file(home.join(".claude.json")).unwrap();
    assert!(CLAUDE.known_folders(&home).is_empty());
    let _ = std::fs::remove_dir_all(&home);
}

/// An empty made-up home folder for one test.
fn scratch_home(name: &str) -> PathBuf {
    let home = fuxx_base::test_temp::dir(&format!("fuxx-claude-home-{name}"));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    home
}

/// Task 0 (`claude-move.jsonl`): after `--resume` from another folder, the transcript stays
/// under the folder the conversation started in. A tab now in the new folder still reads it.
#[test]
fn history_finds_a_moved_conversation() {
    let home = scratch_home("moved");
    let first = home.join("code/scratch");
    let moved = first.join("moved");
    std::fs::create_dir_all(&moved).unwrap();
    let id = "6a1c234d-7469-40ef-b093-c74ad8006c28";
    let first_real = std::fs::canonicalize(&first).unwrap();
    let at = transcript_path(&home, &first_real, id);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, include_str!("../fixtures/claude-transcript.jsonl")).unwrap();
    // The new folder's entry has only an empty `memory/` (as Task 0 found).
    let moved_real = std::fs::canonicalize(&moved).unwrap();
    let new_entry = transcript_path(&home, &moved_real, id);
    std::fs::create_dir_all(new_entry.parent().unwrap().join("memory")).unwrap();
    let start = Start {
        tools: None,
        env: Vec::new(),
        cwd: moved.clone(),
        resume: Some(id.into()),
        new_id: None,
        mode: None,
        model: None,
        effort: None,
        extra_args: Vec::new(),
        branch: None,
    };
    let past = history_in(&home, &start);
    assert_eq!(
        past.first(),
        Some(&Past::You {
            text: "Say hello in one word".into(),
            id: Some("9ae3b190-4bf7-404f-ac4d-4678b6fd9c06".into()),
        }),
        "read from the first folder's entry: {past:?}"
    );
    assert_eq!(past.len(), 4);
    // Another id is found nowhere.
    let other = Start {
        resume: Some("00000000-0000-4000-8000-000000000000".into()),
        ..start
    };
    assert!(history_in(&home, &other).is_empty());
    let _ = std::fs::remove_dir_all(&home);
}

/// The id comes from the sessions file: one that isn't a session id (a path, `..`) is never
/// joined into a path, so nothing outside a transcript is read.
#[test]
fn history_reads_only_a_session_id_s_transcript() {
    let home = scratch_home("escape");
    let projects = home.join(".claude/projects");
    let folder = home.join("code");
    std::fs::create_dir_all(&folder).unwrap();
    let entry = transcript_path(&home, &std::fs::canonicalize(&folder).unwrap(), "x");
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    // Where `../escape` from the folder's entry, or from any entry, would lead.
    let transcript = include_str!("../fixtures/claude-transcript.jsonl");
    std::fs::write(projects.join("escape.jsonl"), transcript).unwrap();
    std::fs::write(home.join(".claude/escape.jsonl"), transcript).unwrap();
    let start = |id: &str| Start {
        tools: None,
        env: Vec::new(),
        cwd: folder.clone(),
        resume: Some(id.into()),
        new_id: None,
        mode: None,
        model: None,
        effort: None,
        extra_args: Vec::new(),
        branch: None,
    };
    for id in ["../escape", "../../escape", "a/../../escape", ""] {
        assert!(history_in(&home, &start(id)).is_empty(), "{id:?}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

/// Claude's folder for a project: its path with `/` and `.` as `-` (M11be's Storage page).
#[test]
fn project_folder_mangles_slash_and_dot() {
    let home = std::path::Path::new("/h/.claude");
    assert_eq!(
        project_folder(home, std::path::Path::new("/a/b.c")),
        std::path::PathBuf::from("/h/.claude/projects/-a-b-c")
    );
}

/// Claude names a project's folder with every character that isn't a letter or a digit as `-`
/// (seen on a real `~/.claude/projects`: an underscore, a dot and a space each became `-`, e.g.
/// `Application Support` → `Application-Support`).
#[test]
fn project_folder_dashes_every_other_character() {
    let home = std::path::Path::new("/h/.claude");
    assert_eq!(
        project_folder(home, std::path::Path::new("/a/b_c d.e")),
        std::path::PathBuf::from("/h/.claude/projects/-a-b-c-d-e")
    );
}
