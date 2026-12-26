use super::*;
use serde_json::{Value, json};
use std::path::PathBuf;

/// Batch 3, chore 2: agy can't go back from fuxx (its rewind is its own terminal UI's): no
/// branching, and Edit's tooltip points at `/rewind` there.
#[test]
fn agy_cannot_branch_and_points_edit_at_its_own_rewind() {
    assert!(!AGY.branching().any());
    let tip = AGY.edit_tip().expect("its own words");
    assert!(tip.contains("/rewind"), "{tip}");
    assert!(tip.contains("Classic View"), "{tip}");
}

// ---- M11ar: subagents ----

const SUBS: &str = include_str!("../fixtures/agy-subagents.jsonl");
const SUB_A: &str = include_str!("../fixtures/agy-subagents-transcript-a.jsonl");
const SUB_B: &str = include_str!("../fixtures/agy-subagents-transcript-b.jsonl");

/// The parent's stream through one translator; then each lane's transcript through it.
fn with_transcripts() -> (Box<dyn Translator>, Vec<Event>) {
    let mut t = AGY.translator();
    let mut out: Vec<Event> = SUBS.lines().flat_map(|l| t.decode(l)).collect();
    let lanes: Vec<String> = out
        .iter()
        .filter_map(|e| match e {
            Event::Follow {
                id, main: false, ..
            } => Some(id.clone()),
            _ => None,
        })
        .collect();
    for (lane, file) in lanes.iter().zip([SUB_A, SUB_B]) {
        for line in file.lines() {
            out.extend(t.decode_followed(lane, line));
        }
    }
    (t, out)
}

/// agy has no prompt suggestions: no flag, no env.
#[test]
fn agy_has_no_suggestions() {
    assert!(AGY.suggestion_flags().is_empty());
    assert!(AGY.process_env(true).is_empty());
}

/// Batch 3, chore 2: headless agy has no rewind or fork (its terminal UI's `/rewind` only),
/// takes no message ids, and a send with one writes the same line.
#[test]
fn agy_reports_no_branching() {
    assert_eq!(AGY.branching(), Branching::default());
    assert_eq!(AGY.fresh_message_id(), None);
    let send = |id: Option<&str>| {
        AGY.translator().encode(&Action::Send {
            text: "hi".into(),
            images: Vec::new(),
            id: id.map(String::from),
            files: Vec::new(),
        })
    };
    assert_eq!(
        send(Some("6a1c234d-7469-40ef-b093-c74ad8006c28")),
        send(None)
    );
}
/// The lanes review, fix 1: a finished agy lane gets the closing bar, whose "Ask Main about
/// it" sends your words to Main as an ordinary turn naming the subagent (agy has no relay).
#[test]
fn a_message_about_a_finished_subagent_goes_to_main() {
    let about = AGY.translator().encode(&Action::About {
        lane: "lane-1".into(),
        label: "Explore".into(),
        text: "What did it find?".into(),
        id: None,
        live: false,
    });
    assert_eq!(about.len(), 1, "one user line");
    let v: Value = serde_json::from_str(&about[0]).unwrap();
    assert_eq!(v["event"], "user");
    let content = v["message"]["content"].as_str().unwrap();
    assert!(content.contains("subagent \"Explore\""), "{content}");
    assert!(content.contains("finished"), "{content}");
    assert!(content.ends_with("\n\nWhat did it find?"), "{content}");
    // A relay still writes nothing: agy's Main can't pass a message on.
    let relay = AGY.translator().encode(&Action::Relay {
        lane: "lane-1".into(),
        label: "Explore".into(),
        text: "hi".into(),
        id: None,
    });
    assert!(relay.is_empty());
}

#[test]
fn a_subagent_step_is_a_row_and_a_lane() {
    let ev = decode_all(SUBS);
    let started: Vec<_> = ev
        .iter()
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
                *controls,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(started.len(), 2, "two subagents, two lanes");
    let (id, label, kind, task, controls) = &started[0];
    assert!(id.ends_with(":2#0"), "the step's id and its place: {id}");
    assert_eq!(label, "a.txt Reader", "its role");
    assert_eq!(kind, "research");
    assert!(task.contains("a.txt"));
    assert!(!controls.stop && !controls.message, "agy offers no control");
    assert!(controls.woken_by_steps, "its steps say it woke");
    // Its row: an ordinary tool row, started and finished.
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::ToolStarted { id: t, name, .. }
            if t == id && name == "Subagent"))
    );
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::ToolFinished { id: t, .. } if t == id))
    );
}

#[test]
fn spawned_starts_following() {
    let ev = decode_all(SUBS);
    let follows: Vec<_> = ev
        .iter()
        .filter_map(|e| match e {
            Event::Follow {
                id,
                path,
                main: false,
            } => Some((id.clone(), path.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(follows.len(), 2);
    assert!(
        follows[0]
            .1
            .ends_with(".system_generated/logs/transcript.jsonl")
    );
    assert!(
        follows[0].1.to_string_lossy().contains("60e6d6ec"),
        "its own file"
    );
}

#[test]
fn two_subagents_are_two_lanes() {
    let (_, ev) = with_transcripts();
    let mut c = crate::agent_conversation::Conversation::new();
    c.you("go".into(), Vec::new());
    for e in ev {
        c.apply(e);
    }
    assert_eq!(c.lanes().len(), 2);
    for lane in c.lanes() {
        assert_eq!(
            c.lane_steps(&lane.id),
            2,
            "{}: read_file, send_message",
            lane.label
        );
    }
}

#[test]
fn a_transcript_line_becomes_the_lanes_steps() {
    let (_, ev) = with_transcripts();
    let lane = ev
        .iter()
        .find_map(|e| match e {
            Event::Follow {
                id, main: false, ..
            } => Some(id.clone()),
            _ => None,
        })
        .unwrap();
    let read = ev.iter().find_map(|e| match e {
        Event::ToolStarted {
            name,
            summary,
            parent: Some(p),
            ..
        } if *p == lane && name == "read_file" => Some(summary.clone()),
        _ => None,
    });
    assert_eq!(read.as_deref(), Some("a.txt"), "its args decoded");
    assert!(
        ev.iter().any(|e| matches!(e, Event::ToolFinished { id, .. }
            if id.starts_with(&format!("{lane}-1-")))),
        "its result finishes it"
    );
    assert!(
        ev.iter().any(
            |e| matches!(e, Event::MessageDone { text, parent: Some(p), .. }
            if *p == lane && text.contains("Reported"))
        ),
        "its words"
    );
}

#[test]
fn the_report_to_the_parent_ends_the_lane() {
    let (_, ev) = with_transcripts();
    let done = ev
        .iter()
        .filter(|e| {
            matches!(
                e,
                Event::SubagentEnded {
                    end: LaneEnd::Done,
                    ..
                }
            )
        })
        .count();
    assert_eq!(done, 2, "each reported to the parent");
}

#[test]
fn a_bad_line_is_skipped() {
    let mut t = AGY.translator();
    assert!(t.decode_followed("l", "not json").is_empty());
    assert!(
        t.decode_followed("l", "{\"type\":\"SYSTEM_MESSAGE\"}")
            .is_empty()
    );
}

#[test]
fn the_turns_end_stops_unreported_lanes() {
    // The parent's stream alone (no transcript read): at its `result` both are cut off.
    let ev = decode_all(SUBS);
    let stopped = ev
        .iter()
        .filter(|e| {
            matches!(
                e,
                Event::SubagentEnded {
                    end: LaneEnd::Stopped,
                    ..
                }
            )
        })
        .count();
    assert_eq!(stopped, 2);
    // With their reports read first, none is.
    let mut t = AGY.translator();
    let lines: Vec<&str> = SUBS.lines().collect();
    let (body, last) = lines.split_at(lines.len() - 1);
    let mut lanes = Vec::new();
    for l in body {
        for e in t.decode(l) {
            if let Event::Follow {
                id, main: false, ..
            } = e
            {
                lanes.push(id);
            }
        }
    }
    for (lane, file) in lanes.iter().zip([SUB_A, SUB_B]) {
        for line in file.lines() {
            t.decode_followed(lane, line);
        }
    }
    let end = t.decode(last[0]);
    assert!(
        !end.iter().any(|e| matches!(e, Event::SubagentEnded { .. })),
        "{end:?}"
    );
}

#[test]
fn only_file_uris_are_followed() {
    assert_eq!(
        followed_path("file:///Users/me/.gemini/a%20b/transcript.jsonl"),
        Some(PathBuf::from("/Users/me/.gemini/a b/transcript.jsonl"))
    );
    assert_eq!(followed_path("https://example.com/t.jsonl"), None);
    assert_eq!(followed_path(""), None);
}

const TEXT: &str = include_str!("../fixtures/agy-text.jsonl");
const TOOLS: &str = include_str!("../fixtures/agy-tools.jsonl");
const RESUME: &str = include_str!("../fixtures/agy-resume.jsonl");
/// The Task 0 recording: the account was out of credits (429 RESOURCE_EXHAUSTED).
const CREDITS: &str = include_str!("../fixtures/agy-credits.jsonl");
/// `--conversation 00000000-…`: agy warns on stderr and starts a new conversation.
const BAD_RESUME: &str = include_str!("../fixtures/agy-bad-resume.jsonl");
const BAD_RESUME_STDERR: &str = include_str!("../fixtures/agy-bad-resume.jsonl.stderr");

#[test]
fn agys_image_limit_is_5_mb_of_the_file() {
    // agy is told the image's path, so the file's own size is what counts.
    assert_eq!(
        AGY.image_limit(),
        crate::providers::ImageLimit::Raw(5 * 1024 * 1024)
    );
}

fn decode_all(text: &str) -> Vec<Event> {
    let mut t = AGY.translator();
    text.lines().flat_map(|l| t.decode(l)).collect()
}

fn start(resume: Option<&str>, mode: Option<&str>, extra: &[&str]) -> Start {
    Start {
        tools: None,
        env: Vec::new(),
        cwd: PathBuf::from("/tmp/fx"),
        resume: resume.map(String::from),
        new_id: None,
        mode: mode.map(String::from),
        extra_args: extra.iter().map(|s| s.to_string()).collect(),
        model: None,
        effort: None,
        branch: None,
    }
}

#[test]
fn agy_text_fixture_streams_then_finishes() {
    let ev = decode_all(TEXT);
    assert_eq!(
        ev.first(),
        Some(&Event::Started {
            conversation: "6a1c234d-7469-40ef-b093-c74ad8006c28".into(),
            model: None,
        })
    );
    let message = "6a1c234d-7469-40ef-b093-c74ad8006c28:1";
    assert!(ev.contains(&Event::TextDelta {
        message: message.into(),
        text: "Hello".into(),
        parent: None,
    }));
    assert!(ev.contains(&Event::MessageDone {
        message: message.into(),
        text: "Hello".into(),
        parent: None,
    }));
    assert!(ev.iter().any(|e| matches!(e, Event::Usage { .. })));
    assert_eq!(
        ev.last(),
        Some(&Event::TurnDone {
            ok: true,
            message: None
        })
    );
    // Your own message (`user_input`) is the tab's to show, not the decoder's.
    assert!(!ev.iter().any(|e| matches!(e, Event::Error(_))));
}

#[test]
fn agy_tools_fixture_pairs_tools() {
    let ev = decode_all(TOOLS);
    let started: Vec<(&str, &str, &str)> = ev
        .iter()
        .filter_map(|e| match e {
            Event::ToolStarted {
                id, name, summary, ..
            } => Some((id.as_str(), name.as_str(), summary.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        started.iter().map(|s| s.1).collect::<Vec<_>>(),
        ["read_file", "edit_file", "run_command", "write_file"]
    );
    for (id, ..) in &started {
        let n = ev
            .iter()
            .filter(|e| matches!(e, Event::ToolFinished { id: f, .. } if f == id))
            .count();
        assert_eq!(n, 1, "tool {id} should finish exactly once");
    }
    assert_eq!(started[0].2, "notes.txt");
    assert_eq!(started[3].2, "task.md");
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ToolStarted { name, summary, detail: Some(ToolDetail::Command(c)), .. }
            if name == "run_command" && summary == "ls" && c == "ls"
    )));
    // `ls`: its output after agy's header, its exit code 0 → ok.
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ToolFinished { ok: true, summary, output: Some(o), .. }
            if summary == "notes.txt" && o.trim() == "notes.txt"
    )));
    // read_file reports a size, not the file.
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ToolFinished { ok: true, summary, .. } if summary == "1 lines, 6 bytes"
    )));
    // Steps that only plan a tool say nothing: one reply, the last.
    let done: Vec<&str> = ev
        .iter()
        .filter_map(|e| match e {
            Event::MessageDone { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(done.len(), 1, "{done:?}");
    assert!(done[0].starts_with("Done."), "{done:?}");
    assert!(matches!(ev.last(), Some(Event::TurnDone { ok: true, .. })));
}

#[test]
fn agy_edits_carry_no_text() {
    let ev = decode_all(TOOLS);
    let edit = ev.iter().find_map(|e| match e {
        Event::ToolStarted {
            name,
            writes,
            texts,
            ..
        } if name == "edit_file" => Some((writes, texts)),
        _ => None,
    });
    let (writes, texts) = edit.expect("an edit_file step");
    assert!(!writes.is_empty());
    assert!(texts.is_empty());
}

#[test]
fn agy_tool_calls_name_written_files_when_they_say() {
    let ev = decode_all(TOOLS);
    let writes: Vec<(&str, &Vec<String>)> = ev
        .iter()
        .filter_map(|e| match e {
            Event::ToolStarted { name, writes, .. } => Some((name.as_str(), writes)),
            _ => None,
        })
        .collect();
    let of = |tool: &str| writes.iter().find(|w| w.0 == tool).map(|w| w.1.clone());
    assert_eq!(of("edit_file"), Some(vec!["/tmp/fx/notes.txt".to_string()]));
    assert_eq!(
        of("write_file"),
        Some(vec![
            "~/.gemini/antigravity-cli/brain/72e5eb35-46f6-4788-9c0f-f93c20324da4/task.md"
                .to_string()
        ])
    );
    assert_eq!(of("read_file"), Some(Vec::new()));
    assert_eq!(of("run_command"), Some(Vec::new()));
}

#[test]
fn a_failing_command_finishes_not_ok() {
    let mut t = AGY.translator();
    let line = |state: &str, output: Option<&str>| {
        let mut info = json!({"name": "run_command",
                "parameters": {"CommandLine": "false"}});
        if let Some(o) = output {
            info["output"] = json!(o);
        }
        json!({"event": "step_update", "step_update": {"conversation_id": "c",
                "step_index": 6, "state": state, "step_type": "tool",
                "tool_name": "run_command", "tool_info": info}})
        .to_string()
    };
    assert!(matches!(
        t.decode(&line("ACTIVE", None)).as_slice(),
        [Event::ToolStarted { id, .. }, Event::Activity { .. }] if id == "c:6"
    ));
    let out = "Created At: x\nCompleted At: x\nCommand exited with code 1.\n\nCommand output:\n";
    assert!(matches!(
        t.decode(&line("DONE", Some(out))).as_slice(),
        [Event::ToolFinished { id, ok: false, .. }, Event::Activity { .. }] if id == "c:6"
    ));
}

#[test]
fn agy_errors_map_to_an_error_row() {
    let ev = decode_all(CREDITS);
    let why = "Your AI credits balance is too low to continue.";
    let errors: Vec<&Event> = ev.iter().filter(|e| matches!(e, Event::Error(_))).collect();
    assert_eq!(errors, [&Event::Error(why.into())]);
    let at = ev.iter().position(|e| matches!(e, Event::Error(_)));
    let done = ev.iter().position(|e| matches!(e, Event::TurnDone { .. }));
    assert!(at < done);
    assert_eq!(
        ev.last(),
        Some(&Event::TurnDone {
            ok: false,
            message: Some(why.into())
        })
    );
}

#[test]
fn an_error_step_with_text_is_its_own_row() {
    let mut t = AGY.translator();
    let step = json!({"event": "step_update", "step_update": {"conversation_id": "c",
            "step_index": 1, "state": "DONE", "step_type": "error_message", "error": "boom"}});
    assert_eq!(t.decode(&step.to_string()), [Event::Error("boom".into())]);
    let result = json!({"event": "result", "result": {"conversation_id": "c",
            "status": "ERROR", "error": "boom"}});
    // The same text again isn't a second row (the turn's message carries it).
    assert_eq!(
        t.decode(&result.to_string()),
        [
            Event::Usage {
                context_pct: None,
                cost_usd: None
            },
            Event::TurnDone {
                ok: false,
                message: Some("boom".into())
            }
        ]
    );
}

#[test]
fn agy_resume_continues_the_conversation() {
    let ev = decode_all(RESUME);
    assert!(matches!(ev.first(),
            Some(Event::Started { conversation, .. }) if conversation == "6a1c234d-7469-40ef-b093-c74ad8006c28"));
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::MessageDone { text, .. } if text == "Hello"))
    );
    assert!(matches!(ev.last(), Some(Event::TurnDone { ok: true, .. })));
}

#[test]
fn every_agy_fixture_decodes_and_garbage_is_silent() {
    for f in [TEXT, TOOLS, RESUME, CREDITS, BAD_RESUME] {
        decode_all(f);
    }
    let mut t = AGY.translator();
    assert!(t.decode("not json").is_empty());
    assert!(t.decode("{}").is_empty());
    assert!(t.decode(r#"{"event":"step_update"}"#).is_empty());
}

#[test]
fn agy_argv_has_mode_and_never_skips_permissions() {
    let head = [
        "agy",
        "-p=",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--mode",
    ];
    let a = AGY.argv(&start(None, None, &[]));
    assert_eq!(a[..7], head);
    assert_eq!(a[7..], ["auto"]);
    assert_eq!(AGY.argv(&start(None, Some("plan"), &[]))[7], "plan");
    // A mode agy doesn't have: its default.
    assert_eq!(AGY.argv(&start(None, Some("yolo"), &[]))[7], "auto");
    let extra = [
        "--dangerously-skip-permissions",
        "--model",
        "gemini-3",
        "--mode",
        "auto",
        "--mode=auto",
        "-p",
        "hi",
        "--print=x",
        "--input-format",
        "text",
        "--output-format=json",
        "--conversation",
        "abc",
        "--continue",
        "--effort=high",
    ];
    let a = AGY.argv(&start(None, None, &extra));
    assert!(!a.iter().any(|w| w == "--dangerously-skip-permissions"));
    assert_eq!(a[7..], ["auto", "--model", "gemini-3", "--effort=high"]);
}

#[test]
fn agy_resume_uses_conversation_flag() {
    let id = "6a1c234d-7469-40ef-b093-c74ad8006c28";
    let a = AGY.argv(&start(Some(id), Some("auto"), &["--model", "m"]));
    assert_eq!(a[7..], ["auto", "--conversation", id, "--model", "m"]);
    assert_eq!(AGY.classic_argv(id), ["agy", "--conversation", id]);
}

#[test]
fn a_process_names_its_conversation_only_by_a_conversation_id() {
    let id = "6a1c234d-7469-40ef-b093-c74ad8006c28";
    assert_eq!(AGY.program(), "agy");
    for args in [
        format!("agy --conversation {id}"),
        format!("agy --conversation={id}"),
        format!(
            "/Users/me/.local/bin/agy -p= --input-format stream-json --mode plan --conversation {id}"
        ),
    ] {
        assert_eq!(
            AGY.conversation_in_args(&args).as_deref(),
            Some(id),
            "{args}"
        );
    }
    for args in [
        "agy",
        "agy -c",
        "agy --conversation",
        "agy --conversation abc",
    ] {
        assert_eq!(AGY.conversation_in_args(args), None, "{args}");
    }
    // Claude's flag names nothing for agy.
    assert_eq!(
        AGY.conversation_in_args(&format!("agy --resume {id}")),
        None
    );
    assert_eq!(AGY.model_label("gemini-3-pro"), "gemini-3-pro");
}

#[test]
fn agy_sends_user_events_and_answers_nothing() {
    let mut t = AGY.translator();
    assert!(t.hello().is_empty());
    let sent = t.encode(&Action::Send {
        text: "hi".into(),
        images: Vec::new(),
        id: None,
        files: Vec::new(),
    });
    assert_eq!(sent.len(), 1);
    let v: Value = serde_json::from_str(&sent[0]).unwrap();
    assert_eq!(v, json!({"event": "user", "message": {"content": "hi"}}));
    for action in [
        Action::Allow { id: "x".into() },
        Action::AlwaysAllow { id: "x".into() },
        Action::Deny {
            id: "x".into(),
            reason: None,
        },
        Action::Interrupt,
    ] {
        assert!(t.encode(&action).is_empty(), "{action:?}");
    }
}

#[test]
fn a_dead_conversation_is_told_by_what_agy_said() {
    assert!(AGY.unknown_conversation(BAD_RESUME_STDERR));
    assert!(AGY.unknown_conversation(
        "warning: conversation \"6a1c234d-7469-40ef-b093-c74ad8006c28\" not found\n"
    ));
    // Other failures are not a dead conversation.
    assert!(!AGY.unknown_conversation(include_str!("../fixtures/agy-credits.jsonl.stderr")));
    assert!(!AGY.unknown_conversation("error: file \"x\" not found"));
    assert!(!AGY.unknown_conversation(""));
    // It goes on in a new conversation, not the one asked for.
    let ev = decode_all(BAD_RESUME);
    assert!(
        matches!(ev.first(), Some(Event::Started { conversation, .. })
            if conversation != "00000000-0000-0000-0000-000000000000")
    );
    assert!(matches!(ev.last(), Some(Event::TurnDone { ok: true, .. })));
}

#[test]
fn agy_info_is_antigravity() {
    let i = AGY.info();
    assert_eq!(
        (i.name, i.label, i.badge, i.badge_rgb),
        ("agy", "Antigravity", "AG", 0x2d4f8a)
    );
    assert!(!i.interrupts);
    assert_eq!(
        i.modes.iter().map(|m| m.id).collect::<Vec<_>>(),
        ["accept-edits", "auto", "plan"]
    );
    assert_eq!(i.default_mode, Some("auto"));
}

/// agy can't be told the id of a new conversation (Ruling 40: its crash orphan is a limit),
/// and only an id of its shape is ever typed into a shell (the classic view).
#[test]
fn agy_chooses_its_own_ids() {
    assert_eq!(AGY.fresh_conversation_id(), None);
    let s = Start {
        new_id: Some("6a1c234d-7469-40ef-b093-c74ad8006c28".into()),
        ..start(None, None, &[])
    };
    assert!(!AGY.argv(&s).iter().any(|w| w.contains("6a1c234d")));
    assert!(AGY.is_conversation_id("6a1c234d-7469-40ef-b093-c74ad8006c28"));
    assert!(!AGY.is_conversation_id("6a1c234d; open -a Calculator"));
}

const MODELS: &str = include_str!("../fixtures/agy-models.txt");
const HELP: &str = include_str!("../fixtures/agy-help.json");

#[test]
fn agy_models_group_by_name_with_effort_ids() {
    let models = read_models(MODELS);
    let opus = models
        .iter()
        .find(|m| m.label == "Claude Opus 5.5")
        .expect("Claude Opus 5.5");
    let high = opus.efforts.iter().find(|e| e.level == "high").unwrap();
    assert_eq!(high.model_id.as_deref(), Some("claude-opus-5-5-high"));
    let levels: Vec<&str> = opus.efforts.iter().map(|e| e.level.as_str()).collect();
    assert_eq!(levels, ["low", "medium", "high"]);
    assert_eq!(opus.id, "claude-opus-5-5");
    // One model per name, however many lines.
    assert_eq!(
        models
            .iter()
            .filter(|m| m.label == "Claude Opus 5.5")
            .count(),
        1
    );
    // A parenthesis that isn't an effort stays in the name; no effort at all.
    let orchestrator = models
        .iter()
        .find(|m| m.label == "Orchestrator (Argon)")
        .unwrap();
    assert!(orchestrator.efforts.is_empty());
    assert_eq!(orchestrator.id, "gemini-pro-orchestrator-g1-pro");
    let hydrogen = models
        .iter()
        .find(|m| m.label == "Gemini 4 Hydrogen")
        .unwrap();
    assert!(hydrogen.efforts.iter().any(|e| e.level == "xhigh"));

    let plain = read_models("m-1\tPlain Model\n");
    assert_eq!(plain.len(), 1);
    assert_eq!(
        (plain[0].id.as_str(), plain[0].label.as_str()),
        ("m-1", "Plain Model")
    );
    assert!(plain[0].efforts.is_empty());
    // Blank and malformed lines (no tab, nothing after it) are skipped.
    assert_eq!(
        read_models("\nno tab here\nid-only\t\n\t\nm-2\tTwo\n").len(),
        1
    );
}

#[test]
fn agy_help_is_its_commands() {
    let c = AGY
        .read_catalog(&[MODELS.to_string(), HELP.to_string()])
        .unwrap();
    let help: Value = serde_json::from_str(HELP).unwrap();
    let listed = help["command"]["data"]["commands"].as_array().unwrap();
    assert_eq!(c.commands.len(), listed.len());
    assert!(c.commands.iter().all(|x| x.kind == CommandKind::Command));
    let config = c.commands.iter().find(|x| x.name == "config").unwrap();
    assert_eq!(config.aliases, ["settings"]);
    assert_eq!(config.about, "Open settings panel");
    assert!(!c.fallback_models);
    assert_eq!(c.mode, None);
    assert!(!c.models.is_empty());
    assert!(read_commands("not json").is_err());
    assert!(read_commands(r#"{"command":{}}"#).is_err());
    // Its probes: the model list, then `/help` in print mode.
    let probes = AGY.catalog_probes();
    assert_eq!(probes[0].argv, ["agy", "models"]);
    assert_eq!(
        probes[1].argv,
        ["agy", "-p", "/help", "--output-format", "json"]
    );
    assert!(
        probes
            .iter()
            .all(|p| p.stdin.is_empty() && p.until.is_none())
    );
}

#[test]
fn agy_argv_carries_the_chosen_model_and_mode() {
    // Task 0: `--model <id as agy models lists it>` alone; an id with an effort plus a
    // different `--effort` is refused, so no `--effort` is passed.
    let mut s = start(None, Some("plan"), &["--model", "x", "--effort", "low"]);
    // Nothing chosen: a preset's flags pass through.
    let a = AGY.argv(&s);
    assert!(
        a.ends_with(&["--model", "x", "--effort", "low"].map(String::from)),
        "{a:?}"
    );
    s.model = Some("claude-opus-5-5-high".into());
    s.effort = Some("high".into());
    let a = AGY.argv(&s);
    assert_eq!(
        a.windows(2)
            .filter(|w| *w == ["--model", "claude-opus-5-5-high"])
            .count(),
        1,
        "{a:?}"
    );
    assert!(!a.iter().any(|w| w == "--effort" || w == "x"), "{a:?}");
    assert!(a.windows(2).any(|w| w == ["--mode", "plan"]));
    // The choice turns into those values by the effort's own id.
    let models = read_models(MODELS);
    let opus = models
        .iter()
        .find(|m| m.label == "Claude Opus 5.5")
        .unwrap();
    assert_eq!(
        AGY.model_flags(opus, Some("high")),
        ("claude-opus-5-5-high".to_string(), None)
    );
    assert_eq!(
        AGY.model_flags(opus, None),
        ("claude-opus-5-5".to_string(), None)
    );
}

#[test]
fn agy_modes_keep_their_names() {
    let ids: Vec<&str> = AGY.info().modes.iter().map(|m| m.id).collect();
    assert_eq!(ids, ["accept-edits", "auto", "plan"]);
    assert!(
        AGY.info()
            .modes
            .iter()
            .all(|m| !m.label.is_empty() && !m.about.is_empty())
    );
}

const USAGE: &str = include_str!("../fixtures/agy-usage.json");

#[test]
fn agy_usage_reads_groups_and_buckets() {
    let groups = AGY.read_usage(USAGE).unwrap();
    let v: Value = serde_json::from_str(USAGE).unwrap();
    let listed = v["command"]["data"]["groups"].as_array().unwrap();
    assert_eq!(groups.len(), listed.len());
    for (g, l) in groups.iter().zip(listed) {
        assert_eq!(g.name, l["name"].as_str().unwrap());
        assert_eq!(g.about.as_deref(), l["description"].as_str());
        let buckets = l["buckets"].as_array().unwrap();
        assert_eq!(g.limits.len(), buckets.len());
        for (limit, b) in g.limits.iter().zip(buckets) {
            let want = UsageLimit::Read {
                // Shown beside "N% used": agy's " Remaining" goes (M11ap).
                name: b["name"]
                    .as_str()
                    .unwrap()
                    .trim_end_matches(" Remaining")
                    .into(),
                left_pct: (b["remaining_fraction"].as_f64().unwrap() * 100.0).round() as u8,
                resets: Some(Reset::At(
                    rfc3339_unix(b["reset_time"].as_str().unwrap()).unwrap(),
                )),
            };
            assert_eq!(*limit, want);
        }
    }
    assert!(matches!(
        groups[0].limits[0],
        UsageLimit::Read { left_pct: 23, .. }
    ));
    // A bucket without a fraction is only its name; no number is made up.
    let odd = r#"{"command":{"data":{"groups":[{"name":"G","buckets":[{"name":"Mystery"}]}]}}}"#;
    let g = AGY.read_usage(odd).unwrap();
    assert_eq!(g[0].about, None);
    assert_eq!(g[0].limits, [UsageLimit::Text("Mystery".into())]);
    assert_eq!(
        AGY.read_usage("not json"),
        Err("Couldn't read usage".into())
    );
    assert!(AGY.read_usage(r#"{"command":{}}"#).is_err());
}

#[test]
fn agy_usage_runs_in_print_mode() {
    let p = AGY.usage_probe().expect("agy has /usage");
    assert_eq!(p.argv, ["agy", "-p", "/usage", "--output-format", "json"]);
    assert!(p.stdin.is_empty() && p.until.is_none());
}

#[test]
fn rfc3339_reads_offsets_and_fractions() {
    for t in [
        "2026-11-22T14:59:00Z",
        "2026-11-22T21:59:00+07:00",
        "2026-11-22T14:59:00.123456+00:00",
    ] {
        assert_eq!(rfc3339_unix(t), Some(1795359540), "{t}");
    }
    assert_eq!(rfc3339_unix("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(rfc3339_unix("2026-11-22T09:59:00-05:00"), Some(1795359540));
    for t in [
        "nonsense",
        "",
        "2026-13-22T14:59:00Z",
        "2026-11-22T14:59:00",
    ] {
        assert_eq!(rfc3339_unix(t), None, "{t}");
    }
}

#[test]
fn agy_set_actions_write_nothing() {
    let mut t = AGY.translator();
    for a in [
        Action::SetModel {
            model: "gemini-3.8-flash-low".into(),
        },
        Action::SetEffort {
            effort: "low".into(),
        },
        Action::SetMode {
            mode: "plan".into(),
        },
    ] {
        assert!(t.encode(&a).is_empty(), "{a:?}");
    }
}

#[test]
fn agy_applies_per_task_0() {
    for kind in [
        ChangeKind::Model,
        ChangeKind::Effort,
        ChangeKind::Mode,
        ChangeKind::Folder,
    ] {
        assert_eq!(AGY.applies(kind), Applies::Restart, "{kind:?}");
    }
}

/// agy knows no folders of its own (moving a conversation is gone since the folder is fixed
/// after the first message).
#[test]
fn agy_knows_no_folders() {
    assert!(AGY.known_folders(Path::new("/nonexistent")).is_empty());
}

/// M11ap: next to "N% used", a bucket's name loses agy's trailing " Remaining".
#[test]
fn bucket_names_drop_remaining() {
    let b = serde_json::json!({"name": "Weekly Limit Remaining", "remaining_fraction": 0.45});
    assert!(matches!(usage_bucket(&b), UsageLimit::Read { name, .. } if name == "Weekly Limit"));
}

// ---- 2026-11-24: agy's skipped questions, answered by a message ----

const ASK: &str = include_str!("../fixtures/agy-ask.jsonl");
const ASK_TRANSCRIPT: &str = include_str!("../fixtures/agy-ask-transcript.jsonl");
const ASK_CONVERSATION: &str = "00000000-0000-0000-0000-000000000000";

/// A translator reading agy's data under `dir`.
fn translator_in(dir: &str) -> AgyTranslator {
    AgyTranslator {
        gemini_dir: Some(PathBuf::from(dir)),
        ..AgyTranslator::default()
    }
}

/// The first turn of the ask recording: its stdout, then (as the follower reads it later)
/// its main transcript's lines up to that turn's end.
fn asked_once(t: &mut AgyTranslator) -> Vec<Event> {
    let mut out: Vec<Event> = ASK.lines().flat_map(|l| t.decode(l)).collect();
    for line in ASK_TRANSCRIPT.lines().take(7) {
        out.extend(t.decode_followed(MAIN_FOLLOW, line));
    }
    out
}

fn questions_of(ev: &[Event]) -> Vec<(String, Vec<Question>)> {
    ev.iter()
        .filter_map(|e| match e {
            Event::Question { id, questions, by } => {
                assert_eq!(*by, None, "Main asks");
                Some((id.clone(), questions.clone()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn agy_init_follows_the_main_transcript() {
    let mut t = translator_in("/Users/me/.gemini");
    let init = ASK.lines().next().unwrap();
    let ev = t.decode(init);
    assert!(matches!(&ev[0], Event::Started { conversation, .. }
            if conversation == ASK_CONVERSATION));
    assert_eq!(
        ev[1],
        Event::Follow {
            id: MAIN_FOLLOW.into(),
            path: PathBuf::from(format!(
                "/Users/me/.gemini/antigravity-cli/brain/{ASK_CONVERSATION}/\
                     .system_generated/logs/transcript.jsonl"
            )),
            main: true,
        }
    );
    // Once per conversation: the same id again (a restart's init) follows nothing new.
    assert_eq!(t.decode(init).len(), 1);
    // A new id (`/clear`): its own transcript.
    let other = init.replace(ASK_CONVERSATION, "6a1c234d-7469-40ef-b093-c74ad8006c28");
    assert!(t.decode(&other).iter().any(|e| matches!(e,
            Event::Follow { path, main: true, .. }
                if path.to_string_lossy().contains("6a1c234d"))));
    // An id that isn't a UUID is never made into a path.
    let mut t = translator_in("/Users/me/.gemini");
    let odd = init.replace(ASK_CONVERSATION, "../../etc");
    assert_eq!(t.decode(&odd).len(), 1);
    // Where agy keeps its data: `$ANTIGRAVITY_GEMINI_DIR`, else `~/.gemini`.
    assert_eq!(
        gemini_dir(Some(OsStr::new("/tmp/g")), Some(OsStr::new("/Users/me"))),
        Some(PathBuf::from("/tmp/g"))
    );
    assert_eq!(
        gemini_dir(Some(OsStr::new("")), Some(OsStr::new("/Users/me"))),
        Some(PathBuf::from("/Users/me/.gemini"))
    );
    assert_eq!(gemini_dir(None, None), None);
    assert_eq!(
        transcript_path(Path::new("/tmp/g"), "c"),
        PathBuf::from("/tmp/g/antigravity-cli/brain/c/.system_generated/logs/transcript.jsonl")
    );
    // Tests never point at your own data.
    let mut t = AGY.translator();
    assert!(t.decode(init).iter().any(|e| matches!(e,
            Event::Follow { path, .. } if path.starts_with("/Users/me/.gemini"))));
}

#[test]
fn agy_skipped_ask_question_becomes_a_question_card() {
    let mut t = translator_in("/Users/me/.gemini");
    let asked = questions_of(&asked_once(&mut t));
    assert_eq!(asked.len(), 1, "{asked:?}");
    let (id, questions) = &asked[0];
    assert_eq!(id, &format!("ask:{ASK_CONVERSATION}:3:0"));
    assert_eq!(
        questions,
        &[Question {
            header: String::new(),
            text: "Which test runner should code/my-app use?".into(),
            options: [
                "(Recommended) Vitest",
                "Jest",
                "Node.js built-in test runner (node:test)"
            ]
            .map(|l| QOption {
                label: l.into(),
                description: String::new(),
                preview: None,
            })
            .to_vec(),
            multi: false,
        }]
    );
    // Read again (a follower started over): never twice.
    for line in ASK_TRANSCRIPT.lines().take(7) {
        assert!(questions_of(&t.decode_followed(MAIN_FOLLOW, line)).is_empty());
    }
    // agy answers nothing for it: the answer is a message.
    assert!(AGY.questions_by_message());
    assert!(
        AGY.question_note()
            .is_some_and(|n| n.contains("new message"))
    );
    let answer = Action::Answer {
        id: id.clone(),
        answers: Vec::new(),
    };
    assert!(t.encode(&answer).is_empty());
}

#[test]
fn agy_main_transcript_adds_no_rows() {
    let mut t = translator_in("/Users/me/.gemini");
    ASK.lines().for_each(|l| {
        t.decode(l);
    });
    for line in ASK_TRANSCRIPT.lines() {
        for e in t.decode_followed(MAIN_FOLLOW, line) {
            assert!(matches!(e, Event::Question { .. }), "{e:?}");
        }
    }
}

#[test]
fn agy_resumed_run_ignores_old_questions() {
    // A resumed run (`--conversation`): its first stdout step is the 7th; the transcript's
    // older ask was the last run's.
    let mut t = translator_in("/Users/me/.gemini");
    t.decode(ASK.lines().next().unwrap());
    // The follower may read the old lines before the run's first step comes.
    let mut ev = Vec::new();
    for line in ASK_TRANSCRIPT.lines().take(7) {
        ev.extend(t.decode_followed(MAIN_FOLLOW, line));
    }
    let step = json!({"event": "step_update", "step_update": {"conversation_id":
            ASK_CONVERSATION, "step_index": 7, "state": "DONE", "step_type": "user_input"}});
    ev.extend(t.decode(&step.to_string()));
    for line in ASK_TRANSCRIPT.lines().skip(7) {
        ev.extend(t.decode_followed(MAIN_FOLLOW, line));
    }
    assert!(questions_of(&ev).is_empty(), "{ev:?}");
    // Held the other way round, this run's own ask still shows once its step is known.
    let mut t = translator_in("/Users/me/.gemini");
    t.decode(ASK.lines().next().unwrap());
    let mut ev = Vec::new();
    for line in ASK_TRANSCRIPT.lines().take(7) {
        ev.extend(t.decode_followed(MAIN_FOLLOW, line));
    }
    assert!(
        questions_of(&ev).is_empty(),
        "held until the run's first step"
    );
    let first = ASK.lines().nth(1).unwrap();
    assert_eq!(questions_of(&t.decode(first)).len(), 1);
}

#[test]
fn agy_answered_ask_shows_no_card() {
    let mut t = translator_in("/Users/me/.gemini");
    ASK.lines().for_each(|l| {
        t.decode(l);
    });
    let lines: Vec<String> = ASK_TRANSCRIPT
        .lines()
        .take(7)
        .map(|l| l.replace("A1: User Skipped", "A1: Vitest"))
        .collect();
    for line in &lines {
        assert!(questions_of(&t.decode_followed(MAIN_FOLLOW, line)).is_empty());
    }
    // A tool result without answer lines settles no ask.
    let (any, skipped) = answer_lines("Created At: x\nCommand exited with code 0.");
    assert!(!any && !skipped);
    assert_eq!(answer_lines("A1: Vitest\nA2: User Skipped"), (true, true));
    assert_eq!(answer_lines("Q1: x\nA: y\nAx: z"), (false, false));
}

#[test]
fn agy_multi_select_and_option_objects() {
    let questions = json!([
        {"is_multi_select": true, "question": "Which checks?",
         "options": [{"label": "Lint", "description": "clippy"}, "Format", 7, {"x": 1}]},
        {"question": "  ", "options": ["a"]},
    ])
    .to_string();
    let mut t = translator_in("/Users/me/.gemini");
    t.decode(ASK.lines().next().unwrap());
    t.decode(ASK.lines().nth(1).unwrap());
    let call = json!({"step_index": 3, "type": "PLANNER_RESPONSE", "tool_calls": [
            {"name": "run_command", "args": {}},
            {"name": "ask_question", "args": {"questions": questions}}]});
    let result = json!({"step_index": 4, "type": "GENERIC",
            "content": "Created At: x\nA1: User Skipped"});
    assert!(t.decode_followed(MAIN_FOLLOW, &call.to_string()).is_empty());
    let asked = questions_of(&t.decode_followed(MAIN_FOLLOW, &result.to_string()));
    assert_eq!(asked.len(), 1);
    let (id, q) = &asked[0];
    assert!(id.ends_with(":3:1"), "the call's place in its step: {id}");
    assert_eq!(q.len(), 1, "the empty question is left out");
    assert!(q[0].multi);
    assert_eq!(
        q[0].options
            .iter()
            .map(|o| (o.label.as_str(), o.description.as_str()))
            .collect::<Vec<_>>(),
        [("Lint", "clippy"), ("Format", "")]
    );
}

#[test]
fn agy_answers_questions_by_message() {
    // The card's message, sent as an ordinary turn: the line agy took in the recording.
    let mut t = translator_in("/Users/me/.gemini");
    let (_, questions) = questions_of(&asked_once(&mut t)).remove(0);
    let text = crate::providers::answers::answer_message(
        &questions,
        &[QAnswer {
            labels: vec!["(Recommended) Vitest".into()],
            other: None,
        }],
    )
    .expect("an answer");
    let said = serde_json::from_str::<Value>(ASK_TRANSCRIPT.lines().nth(7).unwrap()).unwrap();
    let said = said["content"].as_str().unwrap();
    assert!(said.contains(&text), "{text:?} in {said:?}");
    let sent = t.encode(&Action::Send {
        text: text.clone(),
        images: Vec::new(),
        id: None,
        files: Vec::new(),
    });
    assert_eq!(
        serde_json::from_str::<Value>(&sent[0]).unwrap(),
        json!({"event": "user", "message": {"content": text}})
    );
}

#[test]
fn agy_refused_mode_is_its_real_mode() {
    let line = "warning: --mode auto is not available for this account; continuing in the \
                    default mode";
    assert_eq!(
        mode_refusal(line),
        Some(("auto".into(), "accept-edits".into()))
    );
    assert_eq!(
        mode_refusal("--mode=auto is not available, continuing in plan mode"),
        Some(("auto".into(), "plan".into()))
    );
    assert_eq!(mode_refusal("--mode yolo is not available"), None);
    assert_eq!(mode_refusal("warning: conversation \"x\" not found"), None);
    // On stderr, or as a line of its own on stdout; said once.
    let mut t = AGY.translator();
    assert_eq!(
        t.decode_stderr(line),
        [Event::ModeRefused {
            asked: "auto".into(),
            running: "accept-edits".into()
        }]
    );
    assert!(t.decode_stderr(line).is_empty());
    assert!(t.decode(line).is_empty());
    let mut t = AGY.translator();
    assert_eq!(t.decode(line).len(), 1);
    assert!(t.decode_stderr("anything else").is_empty());
}
