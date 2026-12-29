use super::server::{Out, Server, parse_line};
use super::*;
use std::cell::RefCell;

/// `server::handle` over tools whose requests go to `call`.
fn handle(msg: &Value, call: &mut dyn FnMut(Request) -> Result<Value, ApiError>) -> Option<Value> {
    let call = RefCell::new(call);
    let tools = SessionTools(|request| (call.borrow_mut())(request));
    server::handle(msg, &tools, &|| ())
}

fn rpc(id: u64, method: &str, params: serde_json::Value) -> serde_json::Value {
    serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

#[test]
fn initialize_and_list_tools() {
    let mut never = |_: Request| -> Result<serde_json::Value, ApiError> { panic!("no call") };
    let r = handle(&rpc(1, "initialize", serde_json::json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}})), &mut never).unwrap();
    assert_eq!(r["result"]["protocolVersion"], "2025-11-25");
    assert!(r["result"]["capabilities"]["tools"].is_object());
    assert!(
        handle(
            &serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            &mut never
        )
        .is_none()
    );
    let tools = handle(&rpc(2, "tools/list", serde_json::json!({})), &mut never).unwrap();
    let names: Vec<_> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names.len(), 28);
    assert!(names.contains(&"answer".to_string()) && names.contains(&"wait".to_string()));
}

#[test]
fn tools_call_maps_to_requests_and_errors() {
    let mut seen = Vec::new();
    let mut fake = |req: Request| -> Result<serde_json::Value, ApiError> {
        seen.push(req.clone());
        if req.method == "session.answer" {
            Err(ApiError::refused("s4 is not waiting"))
        } else {
            Ok(serde_json::json!({"status": "waiting"}))
        }
    };
    let ok = handle(
        &rpc(
            3,
            "tools/call",
            serde_json::json!({"name": "status", "arguments": {"target": "s4"}}),
        ),
        &mut fake,
    )
    .unwrap();
    assert_eq!(ok["result"]["isError"], false);
    assert_eq!(ok["result"]["content"][0]["text"], "waiting");
    let bad = handle(
        &rpc(
            4,
            "tools/call",
            serde_json::json!({"name": "answer", "arguments": {"target": "s4", "text": "y"}}),
        ),
        &mut fake,
    )
    .unwrap();
    assert_eq!(bad["result"]["isError"], true);
    assert!(
        bad["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("not waiting")
    );
    let unknown = handle(&rpc(5, "nope", serde_json::json!({})), &mut fake).unwrap();
    assert_eq!(unknown["error"]["code"], -32601);
    assert_eq!(seen[0].method, "session.status");
    assert_eq!(seen[0].params["target"], "s4");
}

#[test]
fn invalid_json_is_a_parse_error_with_a_null_id() {
    let e = parse_line("{not json").unwrap_err();
    assert_eq!(e["error"]["code"], -32700);
    assert!(e["id"].is_null());
    assert_eq!(e["jsonrpc"], "2.0");
    assert!(!e.to_string().contains('\n'));
    assert_eq!(parse_line(r#"{"id": 1}"#).unwrap()["id"], 1);
    let mut never = |_: Request| -> Result<serde_json::Value, ApiError> { panic!("no call") };
    let batch = handle(
        &serde_json::json!([rpc(1, "ping", serde_json::json!({}))]),
        &mut never,
    );
    assert_eq!(batch.unwrap()["error"]["code"], -32600);
}

#[test]
fn protocol_version_is_the_clients_when_supported_else_ours() {
    let mut never = |_: Request| -> Result<serde_json::Value, ApiError> { panic!("no call") };
    let version = |v: serde_json::Value, call: &mut dyn FnMut(Request) -> _| {
        let init = rpc(1, "initialize", serde_json::json!({"protocolVersion": v}));
        handle(&init, call).unwrap()["result"]["protocolVersion"].clone()
    };
    assert_eq!(version("2025-06-18".into(), &mut never), "2025-06-18");
    assert_eq!(version("2025-11-25".into(), &mut never), "2025-11-25");
    assert_eq!(version("1999-01-01".into(), &mut never), "2025-11-25");
    assert_eq!(version(serde_json::Value::Null, &mut never), "2025-11-25");
    let init = handle(&rpc(1, "initialize", serde_json::json!({})), &mut never).unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "fuxx");
    assert!(
        init["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("wait")
    );
    assert_eq!(init["jsonrpc"], "2.0");
    assert_eq!(init["id"], 1);
}

#[test]
fn caller_is_added_as_a_number() {
    let mut req = Request {
        id: None,
        method: "session.status".into(),
        params: serde_json::json!({"target": "s4"}),
    };
    add_caller(&mut req, None);
    assert!(req.params.get("caller").is_none());
    add_caller(&mut req, Some(7));
    assert_eq!(req.params["caller"], serde_json::json!(7));
    assert!(req.params["caller"].is_u64());
    assert_eq!(req.params["target"], "s4");
}

#[test]
fn wait_gets_a_default_timeout_and_seconds_become_ms() {
    let mut seen = Vec::new();
    let mut fake = |req: Request| -> Result<serde_json::Value, ApiError> {
        seen.push(req);
        Ok(serde_json::json!({"id": "s4"}))
    };
    let call = |args: serde_json::Value| {
        rpc(
            1,
            "tools/call",
            serde_json::json!({"name": "wait", "arguments": args}),
        )
    };
    let r = handle(&call(serde_json::json!({"target": "s4"})), &mut fake).unwrap();
    assert_eq!(r["result"]["content"][0]["text"], "s4");
    handle(
        &call(serde_json::json!({"for": "done", "timeout": 2.5})),
        &mut fake,
    )
    .unwrap();
    let bad = handle(&call(serde_json::json!({"timeout": "soon"})), &mut fake).unwrap();
    assert_eq!(bad["result"]["isError"], true);
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].method, "session.wait");
    assert_eq!(seen[0].params["timeout_ms"], DEFAULT_WAIT_SECS * 1000);
    assert_eq!(seen[1].params["timeout_ms"], 2500);
    assert_eq!(seen[1].params["for"], "done");
    assert!(seen[1].params.get("timeout").is_none());
}

#[test]
fn arguments_outside_the_schema_are_dropped_and_empty_results_say_ok() {
    let mut seen = Vec::new();
    let mut fake = |req: Request| -> Result<serde_json::Value, ApiError> {
        seen.push(req);
        Ok(serde_json::json!({}))
    };
    let call = rpc(
        1,
        "tools/call",
        serde_json::json!({"name": "send", "arguments": {"text": "hi", "enter": true, "caller": 99, "bogus": 1}}),
    );
    let r = handle(&call, &mut fake).unwrap();
    assert_eq!(r["result"]["content"][0]["text"], "ok");
    assert_eq!(r["result"]["content"][0]["type"], "text");
    let unknown_tool = handle(
        &rpc(2, "tools/call", serde_json::json!({"name": "rm_rf"})),
        &mut fake,
    )
    .unwrap();
    assert_eq!(unknown_tool["error"]["code"], -32602);
    assert_eq!(seen[0].method, "session.send");
    assert_eq!(
        seen[0].params,
        serde_json::json!({"text": "hi", "enter": true})
    );
    assert_eq!(seen.len(), 1);
}

#[test]
fn every_tool_maps_to_its_method() {
    let mut never = |_: Request| -> Result<serde_json::Value, ApiError> { panic!("no call") };
    let tools = handle(&rpc(1, "tools/list", serde_json::json!({})), &mut never).unwrap();
    for tool in tools["result"]["tools"].as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert!(!tool["description"].as_str().unwrap().is_empty(), "{tool}");
    }
    let want = [
        ("list_sessions", "session.list"),
        ("new_session", "session.new"),
        ("send", "session.send"),
        ("press_keys", "session.key"),
        ("read_screen", "session.read"),
        ("status", "session.status"),
        ("question", "session.question"),
        ("answer", "session.answer"),
        ("wait", "session.wait"),
        ("close_session", "session.close"),
        ("focus", "session.focus"),
        ("rename", "session.rename"),
        ("note", "session.note"),
        ("notify", "notify"),
    ];
    for (name, method) in want {
        let mut got = None;
        let mut fake = |req: Request| -> Result<serde_json::Value, ApiError> {
            got = Some(req.method);
            Ok(serde_json::json!({}))
        };
        handle(
            &rpc(1, "tools/call", serde_json::json!({"name": name})),
            &mut fake,
        )
        .unwrap();
        assert_eq!(got.as_deref(), Some(method), "{name}");
    }
}

#[test]
fn mcp_browser_tools_map() {
    let mut never = |_: Request| -> Result<serde_json::Value, ApiError> { panic!("no call") };
    let tools = handle(&rpc(1, "tools/list", serde_json::json!({})), &mut never).unwrap();
    let listed: Vec<String> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    let call = |name: &str, args: serde_json::Value, reply: serde_json::Value| {
        let mut seen = None;
        let mut fake = |req: Request| -> Result<serde_json::Value, ApiError> {
            seen = Some(req);
            Ok(reply.clone())
        };
        let r = handle(
            &rpc(
                1,
                "tools/call",
                serde_json::json!({ "name": name, "arguments": args }),
            ),
            &mut fake,
        )
        .unwrap();
        (seen, r["result"].clone())
    };
    let page = serde_json::json!({"url": "http://localhost:3000/", "title": "App"});
    let cases = [
        (
            "browser_open",
            serde_json::json!({"url": "localhost:3000", "target": "s2"}),
            "browser.open",
        ),
        (
            "browser_snapshot",
            serde_json::json!({}),
            "browser.snapshot",
        ),
        (
            "browser_click",
            serde_json::json!({"ref": "e3"}),
            "browser.click",
        ),
        (
            "browser_fill",
            serde_json::json!({"ref": "e5", "text": "hi"}),
            "browser.fill",
        ),
        (
            "browser_press",
            serde_json::json!({"key": "Enter"}),
            "browser.press",
        ),
        ("browser_read", serde_json::json!({}), "browser.read"),
        (
            "browser_eval",
            serde_json::json!({"js": "1 + 1"}),
            "browser.eval",
        ),
        (
            "browser_wait",
            serde_json::json!({"text": "Hi", "selector": "#go"}),
            "browser.wait",
        ),
        (
            "browser_screenshot",
            serde_json::json!({"path": "/tmp/s.png"}),
            "browser.screenshot",
        ),
        ("browser_url", serde_json::json!({}), "browser.url"),
        ("browser_back", serde_json::json!({}), "browser.back"),
        ("browser_reload", serde_json::json!({}), "browser.reload"),
        ("browser_close", serde_json::json!({}), "browser.close"),
        (
            "browser_comments",
            serde_json::json!({"resolve": 3}),
            "browser.comments",
        ),
    ];
    assert_eq!(cases.len(), 14);
    for (name, args, method) in cases {
        assert!(listed.contains(&name.to_string()), "{name} isn't listed");
        let tool = schema(name);
        let description = tool["description"].as_str().unwrap();
        assert!(
            !description.is_empty() && !description.contains('\n'),
            "{name}"
        );
        let (seen, result) = call(name, args.clone(), serde_json::json!({}));
        let seen = seen.unwrap_or_else(|| panic!("{name} sent nothing"));
        assert_eq!(seen.method, method, "{name}");
        assert_eq!(seen.params, args, "{name}");
        assert_eq!(result["isError"], false, "{name}");
        // Every browser tool can name the session whose browser it drives.
        assert_eq!(
            tool["inputSchema"]["properties"]["target"]["type"], "string",
            "{name}"
        );
    }
    let required = |name: &str| schema(name)["inputSchema"]["required"].clone();
    assert_eq!(required("browser_open"), serde_json::json!(["url"]));
    assert_eq!(required("browser_fill"), serde_json::json!(["ref", "text"]));
    assert_eq!(required("browser_eval"), serde_json::json!(["js"]));
    // Refs go stale: the tools that use them say so.
    for name in ["browser_snapshot", "browser_click", "browser_fill"] {
        let d = schema(name)["description"].as_str().unwrap().to_string();
        assert!(
            d.contains("take a new snapshot after the page changes"),
            "{name}: {d}"
        );
    }
    // wait's timeout is in seconds, like the session wait's; absent leaves fuxx's 30 s.
    let (seen, _) = call(
        "browser_wait",
        serde_json::json!({"text": "Hi", "timeout": 2.5}),
        serde_json::json!({}),
    );
    assert_eq!(
        seen.unwrap().params,
        serde_json::json!({"text": "Hi", "timeout_ms": 2500})
    );
    let (seen, bad) = call(
        "browser_wait",
        serde_json::json!({"text": "Hi", "timeout": "soon"}),
        serde_json::json!({}),
    );
    assert!(seen.is_none());
    assert_eq!(bad["isError"], true);
    // Replies read as the CLI prints them.
    let (_, opened) = call(
        "browser_open",
        serde_json::json!({"url": "x"}),
        page.clone(),
    );
    assert_eq!(
        opened["content"][0]["text"],
        "url: http://localhost:3000/\ntitle: App"
    );
    let (_, clicked) = call(
        "browser_click",
        serde_json::json!({"ref": "e1"}),
        serde_json::json!({}),
    );
    assert_eq!(clicked["content"][0]["text"], "nothing on the page changed");
    let snapshot = serde_json::json!({"url": "u", "title": "t", "nodes": [{"role": "button", "name": "Go", "ref": "e1"}]});
    let (_, outline) = call("browser_snapshot", serde_json::json!({}), snapshot);
    assert!(
        outline["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("[e1] button \"Go\""),
        "{outline}"
    );
}

#[test]
fn mcp_new_session_maps_ssh() {
    let mut seen = Vec::new();
    let mut fake = |req: Request| -> Result<serde_json::Value, ApiError> {
        seen.push(req);
        Ok(serde_json::json!({"id": "s5"}))
    };
    let args = |a: serde_json::Value| {
        rpc(
            1,
            "tools/call",
            serde_json::json!({"name": "new_session", "arguments": a}),
        )
    };
    handle(
        &args(serde_json::json!({"ssh_host": "me@dev", "tmux": true, "name": "box"})),
        &mut fake,
    )
    .unwrap();
    handle(&args(serde_json::json!({"ssh_host": "dev"})), &mut fake).unwrap();
    handle(&args(serde_json::json!({"name": "plain"})), &mut fake).unwrap();
    handle(
        &args(serde_json::json!({"tab": true, "of": "s2"})),
        &mut fake,
    )
    .unwrap();
    let clash = handle(
        &args(serde_json::json!({"ssh_host": "dev", "folder": "/x"})),
        &mut fake,
    )
    .unwrap();
    let tmux_alone = handle(&args(serde_json::json!({"tmux": true})), &mut fake).unwrap();
    assert_eq!(
        seen[0].params,
        serde_json::json!({"name": "box", "ssh": {"host": "me@dev", "tmux": true}})
    );
    assert_eq!(
        seen[1].params,
        serde_json::json!({"ssh": {"host": "dev", "tmux": false}})
    );
    assert_eq!(seen[2].params, serde_json::json!({"name": "plain"}));
    assert_eq!(seen[3].params, serde_json::json!({"tab": true, "of": "s2"}));
    assert_eq!(seen.len(), 4);
    for r in [clash, tmux_alone] {
        assert_eq!(r["result"]["isError"], true, "{r}");
    }
    let props = &schema("new_session")["inputSchema"]["properties"];
    assert_eq!(props["ssh_host"]["type"], "string");
    assert_eq!(props["tmux"]["type"], "boolean");
}

#[test]
fn wait_timeouts_are_capped_and_must_be_numbers() {
    let mut seen = Vec::new();
    let mut fake = |req: Request| -> Result<serde_json::Value, ApiError> {
        seen.push(req);
        Ok(serde_json::json!({"id": "s4"}))
    };
    let call = |args: serde_json::Value| {
        rpc(
            1,
            "tools/call",
            serde_json::json!({"name": "wait", "arguments": args}),
        )
    };
    handle(
        &call(serde_json::json!({"any": true, "timeout": 99999})),
        &mut fake,
    )
    .unwrap();
    handle(
        &call(serde_json::json!({"any": true, "timeout": 21600})),
        &mut fake,
    )
    .unwrap();
    for bad in [
        serde_json::json!(-1),
        serde_json::json!("soon"),
        serde_json::json!(true),
    ] {
        let r = handle(&call(serde_json::json!({ "timeout": bad })), &mut fake).unwrap();
        assert_eq!(r["result"]["isError"], true, "{bad}");
    }
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].params["timeout_ms"], MAX_WAIT_SECS * 1000);
    assert_eq!(seen[1].params["timeout_ms"], 21_600_000);
}

#[test]
fn tools_call_without_a_name_is_invalid_params() {
    let mut never = |_: Request| -> Result<serde_json::Value, ApiError> { panic!("no call") };
    let r = handle(&rpc(1, "tools/call", serde_json::json!({})), &mut never).unwrap();
    assert_eq!(r["error"]["code"], -32602);
    assert_eq!(r["error"]["message"], "tools/call needs a tool name");
}

#[test]
fn descriptions_say_what_exit_split_and_text_mean() {
    let description = |name: &str| schema(name)["description"].as_str().unwrap().to_string();
    let wait = schema("wait");
    let props = &wait["inputSchema"]["properties"];
    let for_ = props["for"]["description"].as_str().unwrap();
    assert!(
        for_.contains("exit (the session closed: its shell ended)"),
        "{for_}"
    );
    let wait_text = description("wait");
    assert!(wait_text.contains("returns immediately"), "{wait_text}");
    assert!(!wait_text.contains("its program exits"), "{wait_text}");
    let text = props["text"]["description"].as_str().unwrap();
    assert!(text.contains("appears after the wait starts"), "{text}");
    assert!(text.contains("echo ALL''DONE"), "{text}");
    let split = schema("new_session")["inputSchema"]["properties"]["split"]["description"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(split.contains("same workspace"), "{split}");
    assert!(!split.contains("instead of"), "{split}");
    let tab = schema("new_session")["inputSchema"]["properties"]["tab"]["description"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(tab.contains("tab in the pane"), "{tab}");
    let list = description("list_sessions");
    assert!(list.contains("* marks the focused session"), "{list}");
}

#[test]
fn descriptions_warn_about_omitting_the_target() {
    let description = |name: &str| schema(name)["description"].as_str().unwrap().to_string();
    let wait = description("wait");
    assert!(wait.contains("any: true"), "{wait}");
    assert!(wait.contains("would only time out"), "{wait}");
    assert!(wait.contains("default 600, max 21600"), "{wait}");
    assert!(
        wait.contains("pass a shorter timeout and call again"),
        "{wait}"
    );
    for name in [
        "close_session",
        "focus",
        "rename",
        "send",
        "press_keys",
        "answer",
    ] {
        assert!(
            description(name).contains("omit target only to act on your own session"),
            "{name}"
        );
    }
}

type Lines = std::sync::Arc<std::sync::Mutex<Vec<serde_json::Value>>>;

/// A server whose `session.wait` blocks until `release` gets a message (or is dropped) and
/// whose other calls answer at once; its reply lines are collected.
fn blocking_server() -> (Server, std::sync::mpsc::Sender<()>, Lines) {
    let (release, blocked) = std::sync::mpsc::channel::<()>();
    let blocked = std::sync::Mutex::new(blocked);
    let tools = SessionTools(move |req: Request| {
        if req.method == "session.wait" {
            let _ = blocked.lock().unwrap().recv();
        }
        Ok(serde_json::json!({"status": "idle", "id": "s4"}))
    });
    let lines: Lines = Default::default();
    let sink = lines.clone();
    let out: Out =
        std::sync::Arc::new(move |v: &serde_json::Value| sink.lock().unwrap().push(v.clone()));
    (Server::new(Arc::new(tools), out), release, lines)
}

fn tool_line(id: u64, name: &str) -> Vec<u8> {
    rpc(id, "tools/call", serde_json::json!({ "name": name }))
        .to_string()
        .into_bytes()
}

fn ids(lines: &Lines) -> Vec<serde_json::Value> {
    let mut ids: Vec<_> = lines
        .lock()
        .unwrap()
        .iter()
        .map(|l| l["id"].clone())
        .collect();
    ids.sort_by_key(|id| id.to_string());
    ids
}

#[test]
fn a_cancelled_call_gets_no_reply() {
    let (mut server, release, lines) = blocking_server();
    server.line(&tool_line(7, "wait"));
    server.line(&tool_line(8, "wait"));
    server.line(br#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":7,"reason":"user"}}"#);
    release.send(()).unwrap();
    release.send(()).unwrap();
    server.finish(std::time::Duration::from_secs(5));
    assert_eq!(ids(&lines), vec![serde_json::json!(8)]);
}

#[test]
fn end_of_input_answers_fast_calls_and_abandons_pending_waits() {
    let (mut server, _release, lines) = blocking_server();
    server.line(&tool_line(1, "wait"));
    server.line(&tool_line(3, "status"));
    server.line(
        &rpc(2, "ping", serde_json::json!({}))
            .to_string()
            .into_bytes(),
    );
    server.line(b"{oops");
    let start = std::time::Instant::now();
    server.finish(std::time::Duration::from_millis(300));
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
    assert_eq!(
        ids(&lines),
        vec![
            serde_json::json!(2),
            serde_json::json!(3),
            serde_json::Value::Null
        ]
    );
}
