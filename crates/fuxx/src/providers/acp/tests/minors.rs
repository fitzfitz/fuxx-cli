//! The M11av review's minors, on the app side (chore after M11av): a missing folder, a diff drawn only when it
//! changed, plain output, a cut-off reply, an image's marker, suggestions off, the protocol settings, history.

use super::*;

#[test]
fn a_missing_folder_isnt_a_missing_program() {
    let mut gone = start(None);
    gone.cwd = PathBuf::from("/nonexistent/fuxx-folder");
    assert_eq!(
        by_name("claude+acp")
            .unwrap()
            .spawn_failure("No such file or directory (os error 2)", &gone),
        None
    );
}

#[test]
fn an_unchanged_diff_isnt_drawn_again() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Write", "kind": "edit",
        "content": [{"type": "diff", "path": "/tmp/fx/a.txt", "oldText": null, "newText": "hi\n"}]}),
        ),
    );
    let (events, _) = decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "title": "Write a.txt"}),
        ),
    );
    assert!(
        matches!(&events[0], Event::ToolChanged { detail: None, summary: Some(s), .. } if s == "Write a.txt"),
        "{events:?}"
    );
}

#[test]
fn a_fenced_output_reads_plain() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "ls", "kind": "execute"}),
        ),
    );
    let (events, _) = decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "```console\nREADME.md\nmain.rs\n```"}}]}),
        ),
    );
    assert!(events.iter().any(|e| matches!(e, Event::ToolFinished { output: Some(o), .. } if o == "README.md\nmain.rs")), "{events:?}");
}

#[test]
fn a_cut_off_reply_says_so() {
    let mut t = translator("claude+acp", &start(None));
    t.encode(&Action::Send {
        text: "go".into(),
        images: Vec::new(),
        id: None,
        files: Vec::new(),
    });
    decode(&mut t, INIT_NEW);
    let (events, _) = decode(
        &mut t,
        r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"max_tokens"}}"#,
    );
    assert_eq!(
        events,
        [
            Event::Notice("The reply was cut off: it reached the agent's length limit".into()),
            Event::TurnDone {
                ok: true,
                message: None
            }
        ]
    );
}

#[test]
fn an_image_goes_by_its_label_to_an_agent_without_images() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let picture = crate::providers::Picture {
        media_type: "image/png",
        bytes: std::sync::Arc::from(Vec::<u8>::new()),
        data: std::sync::Arc::from("aGk="),
        label: Some(std::sync::Arc::from("[Image #1]")),
    };
    let out = t.encode(&Action::Send {
        text: "look".into(),
        images: vec![picture],
        id: None,
        files: Vec::new(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(
        v["params"]["prompt"],
        json!([{"type": "text", "text": "look\n[Image #1]"}])
    );
}

#[test]
fn prompt_suggestions_off_arent_asked_for() {
    let mut t = by_name("claude+acp")
        .unwrap()
        .translator_for(&start(None), false);
    let v: Value = serde_json::from_str(&t.hello()[0]).unwrap();
    assert!(
        v["params"]["clientCapabilities"]["session"]
            .get("promptSuggestions")
            .is_none()
    );
}

#[test]
fn an_acp_tab_replays_its_own_history() {
    assert!(by_name("claude+acp").unwrap().replays_history());
    assert!(!by_name("claude").unwrap().replays_history());
}

/// Your report, 2026-12-11: a command Claude announces before writing it (`rawInput: {}`, "Terminal") read as a
/// command named `Terminal`. Until its input comes it reads "Writing the command…" with no command; the update that
/// brings the command (its title only) shows it at once.
#[test]
fn a_command_not_written_yet_says_so() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let (events, _) = decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Terminal", "kind": "execute",
                   "rawInput": {}, "status": "pending", "content": []}),
        ),
    );
    assert!(
        events.iter().any(
            |e| matches!(e, Event::ToolStarted { summary, detail: None, .. }
            if summary == "Writing the command…")
        ),
        "{events:?}"
    );
    let (events, _) = decode(
        &mut t,
        &update(
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "title": "ls",
                   "rawInput": {"command": "ls"}}),
        ),
    );
    assert!(
        matches!(&events[0], Event::ToolChanged { summary: Some(s), detail: Some(crate::providers::ToolDetail::Command(c)), .. }
            if s == "ls" && c == "ls"),
        "{events:?}"
    );
}
