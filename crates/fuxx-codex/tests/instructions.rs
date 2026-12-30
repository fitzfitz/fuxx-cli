//! Extra instructions (the temp-files chore): fuxx's text reaches Codex as the thread's developer instructions, when
//! it starts and when it resumes; without any, the requests are as before.

mod common;

use common::*;
use fuxx_acp::{AgentClient, OpenOptions, SessionId};
use fuxx_codex::CodexClient;
use serde_json::{Value, json};

const LINE: &str = "For scratch files, use $TMPDIR, not /tmp.";

/// The params of the request that opens the thread (`thread/start`, or `thread/resume` for `resume`).
fn opening(instructions: Option<&str>, resume: Option<&str>) -> Value {
    let mut c = CodexClient::new(OpenOptions {
        cwd: "/tmp/fx".into(),
        resume: resume.map(|s| SessionId(s.into())),
        branch: None,
        client_version: "0.13.17".into(),
        prompt_suggestions: true,
        instructions: instructions.map(String::from),
        tools: None,
    });
    c.hello();
    let (_, out) = feed(&mut c, &json!({"id": 1, "result": {}}).to_string());
    let method = if resume.is_some() {
        "thread/resume"
    } else {
        "thread/start"
    };
    sent(&out, method)[0]["params"].clone()
}

#[test]
fn thread_start_carries_developer_instructions() {
    assert_eq!(opening(Some(LINE), None)["developerInstructions"], LINE);
    assert!(opening(None, None).get("developerInstructions").is_none());
}

#[test]
fn thread_resume_carries_developer_instructions() {
    let params = opening(Some(LINE), Some("t1"));
    assert_eq!(params["threadId"], "t1");
    assert_eq!(params["developerInstructions"], LINE);
    assert!(
        opening(None, Some("t1"))
            .get("developerInstructions")
            .is_none()
    );
}
