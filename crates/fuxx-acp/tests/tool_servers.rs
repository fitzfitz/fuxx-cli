//! fuxx's own tool server (M11bf): a session opens, loads and starts afresh with it; without one, with none.

mod common;

use common::*;
use fuxx_acp::{AcpAction, AcpClient, OpenOptions, SessionId, ToolServer};
use serde_json::{Value, json};
use std::time::Duration;

fn server() -> ToolServer {
    ToolServer {
        name: "fuxx_tabs".into(),
        command: "/bin/fuxx".into(),
        args: vec!["tab-tools".into()],
        env: vec![("FUXX_TABS_SECRET".into(), "s3cret".into())],
        call_limit: Duration::from_secs(570),
    }
}

fn client_with(resume: Option<&str>, tools: Option<ToolServer>) -> AcpClient {
    let mut c = AcpClient::new(
        &AGENT,
        OpenOptions {
            cwd: "/tmp/fx".into(),
            resume: resume.map(|s| SessionId(s.into())),
            branch: None,
            client_version: "0.13.16".into(),
            prompt_suggestions: true,
            instructions: None,
            tools,
        },
    );
    c.hello();
    c
}

fn expected() -> Value {
    json!([{
        "name": "fuxx_tabs",
        "command": "/bin/fuxx",
        "args": ["tab-tools"],
        "env": [{"name": "FUXX_TABS_SECRET", "value": "s3cret"}],
    }])
}

#[test]
fn a_session_opens_and_loads_with_the_server() {
    for (resume, method) in [(None, "session/new"), (Some("s-old"), "session/load")] {
        let mut c = client_with(resume, Some(server()));
        let (_, out) = feed(&mut c, INIT_OK);
        let asked = parse(&out[0]);
        assert_eq!(asked["method"], method);
        assert_eq!(asked["params"]["mcpServers"], expected());
        let mut c = client_with(resume, None);
        let (_, out) = feed(&mut c, INIT_OK);
        assert_eq!(parse(&out[0])["params"]["mcpServers"], json!([]));
    }
}

#[test]
fn a_fresh_session_has_it_too() {
    let mut c = client_with(None, Some(server()));
    feed(&mut c, &format!("{INIT_OK}\n{NEW_OK}"));
    let out = c.act(AcpAction::NewSession).lines;
    assert_eq!(parse(&out[0])["params"]["mcpServers"], expected());
}

#[test]
fn a_log_line_never_shows_the_secret() {
    let said = format!("{:?}", server());
    assert!(
        said.contains("FUXX_TABS_SECRET") && !said.contains("s3cret"),
        "{said}"
    );
}
