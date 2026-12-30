//! Extra instructions (the temp-files chore): fuxx's text reaches an agent whose profile takes them (Claude, as
//! `_meta.systemPrompt.append`) when a session opens or loads; any other agent's session is opened as before.

mod common;

use common::*;
use fuxx_acp::profiles::claude;
use fuxx_acp::{AcpClient, AcpProfile, OpenOptions, SessionId};
use serde_json::Value;

const LINE: &str = "For scratch files, use $TMPDIR, not /tmp.";

/// The params of the request `profile`'s client opens its session with.
fn opening(profile: &'static dyn AcpProfile, resume: Option<&str>) -> Value {
    let mut c = AcpClient::new(
        profile,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: resume.map(|s| SessionId(s.into())),
            branch: None,
            client_version: "0.13.16".into(),
            prompt_suggestions: true,
            instructions: Some(LINE.into()),
            tools: None,
        },
    );
    c.hello();
    let (_, out) = feed(&mut c, INIT_OK);
    parse(&out[0])["params"].clone()
}

#[test]
fn claude_new_session_appends_the_line() {
    let params = opening(&claude::PROFILE, None);
    assert_eq!(params["_meta"]["systemPrompt"]["append"], LINE);
}

#[test]
fn claude_load_session_appends_the_line() {
    let params = opening(&claude::PROFILE, Some("s-old"));
    assert_eq!(params["sessionId"], "s-old");
    assert_eq!(params["_meta"]["systemPrompt"]["append"], LINE);
}

#[test]
fn another_agent_opens_without_meta() {
    let params = opening(&AGENT, None);
    assert!(params.get("_meta").is_none(), "{params}");
}
