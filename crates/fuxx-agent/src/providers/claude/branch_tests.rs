//! Batch 3, chore 2 (Rewind and Fork, the provider core): message ids, the forked resume, the
//! branch point from the transcript, file checkpoints and their rewind (Claude Code 2.1.330's
//! `--help` and its binary's strings; no model called).

use super::*;
use serde_json::{Value, json};

fn start(resume: Option<&str>, new_id: Option<&str>, branch: Option<Branch>) -> Start {
    Start {
        tools: None,
        env: Vec::new(),
        cwd: PathBuf::from("/tmp/fx"),
        resume: resume.map(String::from),
        new_id: new_id.map(String::from),
        mode: None,
        model: None,
        effort: None,
        extra_args: Vec::new(),
        branch,
    }
}

const S: &str = "6a1c234d-7469-40ef-b093-c74ad8006c28";
const N: &str = "11111111-2222-4333-8444-555555555555";
const P: &str = "c6775dd7-1a5a-4e4a-975c-aab3efe12bf8";
const U: &str = "9ae3b190-4bf7-404f-ac4d-4678b6fd9c06";

#[test]
fn claude_can_rewind_fork_and_undo_files() {
    assert_eq!(
        CLAUDE.branching(),
        Branching {
            rewind: true,
            fork: true,
            files: true
        }
    );
    let id = CLAUDE.fresh_message_id().expect("Claude takes fuxx's ids");
    assert!(uuid_shaped(&id), "{id}");
}

#[test]
fn a_send_carries_its_message_id_and_the_echo_names_it() {
    let mut t = CLAUDE.translator();
    let out = t.encode(&Action::Send {
        text: "hi".into(),
        images: Vec::new(),
        id: Some(U.into()),
        files: Vec::new(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(
        v,
        json!({"type":"user","uuid":U,"message":{"role":"user","content":"hi"}})
    );
    // No id: the line as before.
    let out = t.encode(&Action::Send {
        text: "hi".into(),
        images: Vec::new(),
        id: None,
        files: Vec::new(),
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert!(v.get("uuid").is_none(), "{v}");
    let echo = json!({"type":"user","isReplay":true,"uuid":U,
        "message":{"role":"user","content":"hi"},"session_id":"s"})
    .to_string();
    assert_eq!(
        CLAUDE.translator().decode(&echo),
        [Event::Taken { id: Some(U.into()) }]
    );
}

#[test]
fn history_keeps_each_messages_id() {
    let past = transcript_events(include_str!("../fixtures/claude-transcript.jsonl"));
    let yours: Vec<(String, Option<String>)> = past
        .into_iter()
        .filter_map(|p| match p {
            Past::You { text, id } => Some((text, id)),
            Past::Relay { .. } | Past::Event(_) => None,
        })
        .collect();
    assert_eq!(yours[0], ("Say hello in one word".into(), Some(U.into())));
    assert_eq!(
        yours[1].1.as_deref(),
        Some("4d02f791-3abf-497c-b3fe-3503c2c8f4b2")
    );
}

/// Rewind and Fork both start a forked session (the old transcript untouched, so Undo
/// Rewind can go back to it): resume S at the cut message's parent, under fuxx's new id.
#[test]
fn a_branch_resumes_at_its_point_and_forks_under_the_new_id() {
    let from = |at: Option<&str>| Branch {
        from: S.into(),
        at: at.map(String::from),
    };
    let argv = CLAUDE.argv(&start(Some(S), Some(N), Some(from(Some(P)))));
    let tail: Vec<&str> = argv.iter().map(String::as_str).collect();
    let at = |flag: &str| tail.iter().position(|a| *a == flag);
    let after = |flag: &str| at(flag).map(|i| tail[i + 1]);
    assert_eq!(after("--resume"), Some(S));
    assert_eq!(after("--resume-session-at"), Some(P));
    assert!(at("--fork-session").is_some(), "{tail:?}");
    assert_eq!(after("--session-id"), Some(N));
    assert_eq!(
        tail.iter().filter(|a| **a == "--resume").count(),
        1,
        "one resume: {tail:?}"
    );
    // The first message cut: nothing to keep, a fresh conversation under N.
    let argv = CLAUDE.argv(&start(Some(S), Some(N), Some(from(None))));
    assert!(
        !argv
            .iter()
            .any(|a| a == "--resume" || a == "--fork-session")
    );
    let i = argv.iter().position(|a| a == "--session-id").unwrap();
    assert_eq!(argv[i + 1], N);
    // A preset's own branch flags are fuxx's: dropped.
    let mut s = start(Some(S), None, None);
    s.extra_args = [
        "--fork-session",
        "--resume-session-at",
        "x",
        "--rewind-files",
        "y",
    ]
    .map(String::from)
    .to_vec();
    let argv = CLAUDE.argv(&s);
    for flag in ["--fork-session", "--resume-session-at", "--rewind-files"] {
        assert!(!argv.iter().any(|a| a == flag), "{flag}: {argv:?}");
    }
}

fn write_transcript(home: &Path, cwd: &Path, id: &str, text: &str) {
    let at = transcript_path(home, &std::fs::canonicalize(cwd).unwrap(), id);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

/// A tab on an added account (M11aw) reads its transcript from the account's folder, and its
/// one-off rewind runs on that account, not on your own login.
#[test]
fn an_accounts_tab_reads_and_rewinds_on_its_account() {
    let home = fuxx_base::test_temp::dir("fuxx-claude-account-own");
    let account = fuxx_base::test_temp::dir("fuxx-claude-account-folder");
    for dir in [&home, &account] {
        let _ = std::fs::remove_dir_all(dir);
    }
    let cwd = home.join("code/my-app");
    std::fs::create_dir_all(&cwd).unwrap();
    let text = include_str!("../fixtures/claude-transcript.jsonl");
    write_transcript(&account, &cwd, S, text);
    let dir = account.join(".claude").display().to_string();
    let mut s = start(Some(S), None, None);
    s.cwd = cwd;
    assert!(history_in(&home, &s).is_empty(), "your own login has none");
    s.env = vec![("CLAUDE_CONFIG_DIR".into(), dir.clone())];
    assert!(!history_in(&home, &s).is_empty());
    let probe = CLAUDE.rewind_files_probe(&s, U).unwrap();
    assert!(probe.env.contains(&("CLAUDE_CONFIG_DIR".into(), dir)));
    let _ = [home, account].map(std::fs::remove_dir_all);
}

/// The point to resume at is the cut message's `parentUuid` (any chain entry); the first
/// message has none. Read off the UI thread, from the transcript `history` reads.
#[test]
fn the_branch_point_is_the_messages_parent_in_the_transcript() {
    let home = fuxx_base::test_temp::dir("fuxx-claude-branch-point");
    let _ = std::fs::remove_dir_all(&home);
    let cwd = home.join("code/my-app");
    std::fs::create_dir_all(&cwd).unwrap();
    let lines = [
        json!({"type":"user","uuid":"a","parentUuid":null,
            "message":{"role":"user","content":"first"}}),
        json!({"type":"assistant","uuid":"b","parentUuid":"a",
            "message":{"id":"m","role":"assistant","content":[{"type":"text","text":"ok"}]}}),
        json!({"type":"system","uuid":"c","parentUuid":"b","subtype":"x"}),
        json!({"type":"user","uuid":"d","parentUuid":"c",
            "message":{"role":"user","content":"second"}}),
    ]
    .map(|v| v.to_string())
    .join("\n");
    write_transcript(&home, &cwd, S, &lines);
    let mut s = start(Some(S), None, None);
    s.cwd = cwd.clone();
    assert_eq!(
        CLAUDE.branch_point(&home, &s, "d"),
        Ok(BranchPoint {
            message: "d".into(),
            parent: Some("c".into()),
            from: None,
        })
    );
    assert_eq!(
        CLAUDE.branch_point(&home, &s, "a"),
        Ok(BranchPoint {
            message: "a".into(),
            parent: None,
            from: None,
        })
    );
    // Not a message of yours, or not there at all: said.
    assert!(CLAUDE.branch_point(&home, &s, "b").is_err());
    assert!(CLAUDE.branch_point(&home, &s, "zz").is_err());
    // No conversation, or not a session id: nothing read.
    assert!(
        CLAUDE
            .branch_point(&home, &start(None, None, None), "d")
            .is_err()
    );
    let mut odd = s.clone();
    odd.resume = Some("../x".into());
    assert!(CLAUDE.branch_point(&home, &odd, "d").is_err());
    let _ = std::fs::remove_dir_all(&home);
}

/// Claude keeps file checkpoints in stream-json only with this set (its binary:
/// `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING`, vetoed by `…_DISABLE_FILE_CHECKPOINTING`);
/// the suggestion variable joins it while suggestions are on.
#[test]
fn claude_runs_with_file_checkpoints_on() {
    let on = (
        "CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING".to_string(),
        "true".to_string(),
    );
    let suggest = (
        "CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION".to_string(),
        "1".to_string(),
    );
    // M11bj: the Task tools, without which headless Claude keeps no task list.
    let tasks = ("CLAUDE_CODE_ENABLE_TODO_TOOLS".to_string(), "1".to_string());
    assert_eq!(CLAUDE.process_env(false), [on.clone(), tasks.clone()]);
    assert_eq!(CLAUDE.process_env(true), [on, tasks, suggest]);
}

/// Batch 3, wave 3: × on a message Claude hasn't read asks it to drop it from its queue
/// (`cancel_async_message`, Claude Code 2.1.330); its answer says whether it went.
#[test]
fn cancelling_a_queued_message_asks_claude_and_its_answer_decodes() {
    let mut t = CLAUDE.translator();
    let out = t.encode(&Action::CancelQueued { id: U.into() });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["type"], "control_request");
    assert_eq!(
        v["request"],
        json!({"subtype":"cancel_async_message","message_uuid":U})
    );
    let rid = v["request_id"].as_str().unwrap().to_string();
    assert!(rid.starts_with("fuxx-cancel-"), "{rid}");
    let gone = json!({"type":"control_response","response":{"subtype":"success",
        "request_id":rid,"response":{"cancelled":true,"message_uuid":U}}})
    .to_string();
    assert_eq!(
        t.decode(&gone),
        [Event::QueuedCancelled {
            id: U.into(),
            cancelled: true
        }]
    );
    assert!(t.decode(&gone).is_empty(), "answered once");
    // Already taken in: not cancelled. A refusal (an older Claude) is not either.
    let out = t.encode(&Action::CancelQueued { id: U.into() });
    let rid = serde_json::from_str::<Value>(&out[0]).unwrap()["request_id"]
        .as_str()
        .unwrap()
        .to_string();
    let taken = json!({"type":"control_response","response":{"subtype":"success",
        "request_id":rid,"response":{"cancelled":false}}})
    .to_string();
    assert_eq!(
        t.decode(&taken),
        [Event::QueuedCancelled {
            id: U.into(),
            cancelled: false
        }]
    );
    let out = t.encode(&Action::CancelQueued { id: U.into() });
    let rid = serde_json::from_str::<Value>(&out[0]).unwrap()["request_id"]
        .as_str()
        .unwrap()
        .to_string();
    let refused = json!({"type":"control_response","response":{"subtype":"error",
        "request_id":rid,"error":"Unsupported control request subtype"}})
    .to_string();
    assert_eq!(
        t.decode(&refused),
        [Event::QueuedCancelled {
            id: U.into(),
            cancelled: false
        }]
    );
}

#[test]
fn rewind_files_asks_claude_and_its_answer_decodes() {
    let mut t = CLAUDE.translator();
    let out = t.encode(&Action::RewindFiles {
        message: U.into(),
        dry_run: true,
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert_eq!(v["type"], "control_request");
    assert_eq!(
        v["request"],
        json!({"subtype":"rewind_files","user_message_id":U,"dry_run":true})
    );
    let rid = v["request_id"].as_str().unwrap().to_string();
    assert!(rid.starts_with("fuxx-rewind-"), "{rid}");
    let answer = json!({"type":"control_response","response":{"subtype":"success",
        "request_id":rid,"response":{"canRewind":true,"filesChanged":["src/a.rs","b.md"],
        "insertions":3,"deletions":1}}})
    .to_string();
    assert_eq!(
        t.decode(&answer),
        [Event::FilesRewound {
            message: U.into(),
            dry_run: true,
            outcome: FileRewind {
                can_rewind: true,
                error: None,
                files: vec!["src/a.rs".into(), "b.md".into()],
                insertions: Some(3),
                deletions: Some(1),
            },
        }]
    );
    // Asked again for real: refused by Claude (an error answer).
    let out = t.encode(&Action::RewindFiles {
        message: U.into(),
        dry_run: false,
    });
    let v: Value = serde_json::from_str(&out[0]).unwrap();
    assert!(
        v["request"].get("dry_run").is_none(),
        "only a dry run says so"
    );
    let rid = v["request_id"].as_str().unwrap().to_string();
    let refused = json!({"type":"control_response","response":{"subtype":"error",
        "request_id":rid,"error":"No file checkpoint for this message"}})
    .to_string();
    let ev = t.decode(&refused);
    assert!(
        matches!(&ev[..], [Event::FilesRewound { dry_run: false, outcome, .. }]
            if !outcome.can_rewind
                && outcome.error.as_deref() == Some("No file checkpoint for this message")),
        "{ev:?}"
    );
    // Answered once: a repeat is nobody's.
    assert!(t.decode(&refused).is_empty());
}

/// The process isn't running: a one-off `--rewind-files` on the conversation (it needs no
/// prompt and exits), with checkpoints on.
#[test]
fn the_one_off_rewind_needs_no_prompt() {
    let probe = CLAUDE
        .rewind_files_probe(&start(Some(S), None, None), U)
        .expect("Claude can");
    assert_eq!(
        probe.argv,
        ["claude", "-p", "--resume", S, "--rewind-files", U]
    );
    assert!(probe.stdin.is_empty());
    assert_eq!(probe.env, CLAUDE.process_env(false));
    assert!(
        CLAUDE
            .rewind_files_probe(&start(None, None, None), U)
            .is_none()
    );
    assert!(
        CLAUDE
            .rewind_files_probe(&start(Some("../x"), None, None), U)
            .is_none()
    );
    assert!(
        CLAUDE
            .rewind_files_probe(&start(Some(S), None, None), "-rm")
            .is_none(),
        "only an id"
    );
}
