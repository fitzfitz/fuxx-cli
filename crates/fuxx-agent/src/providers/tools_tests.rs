//! fuxx's own tools (M11bf) given to each agent its own way: who can take them, for how long, and how.

use super::*;
use fuxx_acp::ToolServer;
use serde_json::{Value, json};
use std::time::Duration;

fn server() -> ToolServer {
    ToolServer {
        name: "fuxx_tabs".into(),
        command: "/bin/fuxx".into(),
        args: vec!["tab-tools".into()],
        env: vec![("FUXX_TABS_SECRET".into(), "s3cret".into())],
        call_limit: Duration::from_secs(1530),
    }
}

#[test]
fn how_long_each_agent_waits_for_a_tool() {
    let minutes = |id: &str| by_name(id).unwrap().tool_wait().map(|w| w.as_secs() / 60);
    let got = [
        "claude",
        "agy",
        "claude+acp",
        "agy+acp",
        "codex+acp",
        "gemini+acp",
        "opencode+acp",
    ]
    .map(minutes);
    // agy over its terminal protocol can't take a tool server for one session.
    assert_eq!(
        got,
        [
            Some(25),
            None,
            Some(25),
            Some(9),
            Some(25),
            Some(9),
            Some(9)
        ]
    );
}

#[test]
fn claude_reads_its_server_from_a_file() {
    let claude = by_name("claude").unwrap();
    let file: Value = serde_json::from_str(&claude.tools_file(&server()).unwrap()).unwrap();
    assert_eq!(
        file,
        json!({"mcpServers": {"fuxx_tabs": {
            "type": "stdio",
            "command": "/bin/fuxx",
            "args": ["tab-tools"],
            "env": {"FUXX_TABS_SECRET": "s3cret"},
            "timeout": 1_530_000,
        }}})
    );
    for id in ["claude+acp", "codex+acp", "gemini+acp"] {
        assert!(by_name(id).unwrap().tools_file(&server()).is_none());
    }
}

#[test]
fn claudes_command_line_names_the_file_beside_yours() {
    let claude = by_name("claude").unwrap();
    let yours = Start {
        extra_args: vec!["--mcp-config".into(), "mine.json".into()],
        ..Start::default()
    };
    let with = Start {
        tools: Some(Tools::File("/tmp/t/tools.json".into())),
        ..yours.clone()
    };
    let configs = |start: &Start| -> Vec<String> {
        claude
            .argv(start)
            .windows(2)
            .filter(|w| w[0] == "--mcp-config")
            .map(|w| w[1].clone())
            .collect()
    };
    assert_eq!(configs(&with), ["/tmp/t/tools.json", "mine.json"]);
    assert_eq!(configs(&yours), ["mine.json"]);
}

#[test]
fn a_native_agent_gets_its_server_as_the_session_opens() {
    let start = Start {
        cwd: "/tmp/fx".into(),
        tools: Some(Tools::Server(server())),
        ..Start::default()
    };
    let mut t = by_name("opencode+acp")
        .unwrap()
        .translator_for(&start, true);
    t.hello();
    t.decode(r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}"#);
    let out: Vec<Value> = t
        .take_lines()
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(out[0]["method"], "session/new");
    assert_eq!(out[0]["params"]["mcpServers"][0]["name"], "fuxx_tabs");
}
