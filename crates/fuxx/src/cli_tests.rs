use super::*;

fn p(a: &[&str]) -> Result<Cli, String> {
    parse(
        &a.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        Some(3),
    )
}
fn call(c: Result<Cli, String>) -> (Request, bool, bool) {
    match c.unwrap() {
        Cli::Call {
            request,
            json,
            stream,
            ..
        } => (request, json, stream),
        _ => panic!("not a call"),
    }
}

#[test]
fn link_open_parses_with_its_caller() {
    let url = "http://localhost:5173";
    match p(&["link", "open", url]).unwrap() {
        Cli::Call {
            command,
            request,
            json,
            stream,
        } => {
            assert_eq!((command, json, stream), ("link open", false, false));
            assert_eq!(request.method, "link.open");
            assert_eq!(request.params, json!({"url": url, "caller": 3}));
        }
        other => panic!("not a call: {other:?}"),
    }
    let (r, json, _) = call(p(&["--json", "link", "open", "--", "--odd"]));
    assert!(json);
    assert_eq!(r.params["url"], "--odd");
    for bad in [
        &["link"][..],
        &["link", "bogus"],
        &["link", "open"],
        &["link", "open", url, url],
        &["link", "open", "--session", "s1", url],
    ] {
        let e = p(bad).unwrap_err();
        assert!(e.starts_with("fuxx link"), "{bad:?}: {e}");
    }
    // Chore 35: an absolute path to a page goes as its file:// address; a relative one as
    // it is (the shim makes it absolute).
    let (r, ..) = call(p(&["link", "open", "/x/my app/index.html"]));
    assert_eq!(r.params["url"], "file:///x/my%20app/index.html");
    let (r, ..) = call(p(&["link", "open", "my-app/index.html"]));
    assert_eq!(r.params["url"], "my-app/index.html");
    assert!(USAGE.contains("link open URL"));
    assert_eq!(render("link open", &json!({}), false), "");
}

#[test]
fn link_open_from_an_agent_tab_names_it() {
    let url = "http://localhost:5173";
    let no_caller = |a: &[&str]| parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), None);
    let (r, ..) = call(Ok(with_agent(
        no_caller(&["link", "open", url]).unwrap(),
        Some("a2"),
    )));
    assert_eq!(r.params, json!({"url": url, "agent": "a2"}));
    // A terminal's caller wins; an empty or missing agent adds nothing; other commands too.
    let (r, ..) = call(Ok(with_agent(
        p(&["link", "open", url]).unwrap(),
        Some("a2"),
    )));
    assert_eq!(r.params, json!({"url": url, "caller": 3}));
    let (r, ..) = call(Ok(with_agent(
        no_caller(&["link", "open", url]).unwrap(),
        Some(""),
    )));
    assert_eq!(r.params, json!({"url": url}));
    let (r, ..) = call(Ok(with_agent(no_caller(&["ls"]).unwrap(), Some("a2"))));
    assert_eq!(r.params, json!({}));
}

#[test]
fn only_no_args_or_psn_opens_the_app() {
    assert!(matches!(p(&[]), Ok(Cli::Gui)));
    assert!(matches!(p(&["-psn_0_123"]), Ok(Cli::Gui)));
    assert!(matches!(p(&["mcp"]), Ok(Cli::Mcp)));
    assert!(matches!(p(&["tab-tools"]), Ok(Cli::TabTools)));
    assert!(!USAGE.contains("tab-tools"), "its agent starts it, not you");
}

#[test]
fn the_browser_probe_parses_and_stays_out_of_help() {
    assert!(matches!(p(&["__browser-probe"]), Ok(Cli::BrowserProbe)));
    assert!(p(&["__browser-probe", "--bogus"]).is_err());
    assert!(p(&["--json", "__browser-probe"]).is_err());
    assert!(!USAGE.contains("__browser"));
    let Ok(Cli::Help(usage)) = p(&["help"]) else {
        panic!("help didn't parse")
    };
    assert!(!usage.contains("__browser"));
}

#[test]
fn the_pane_browser_probe_parses_and_stays_out_of_help() {
    assert!(matches!(
        p(&["__pane-browser-probe"]),
        Ok(Cli::PaneBrowserProbe)
    ));
    assert!(p(&["__pane-browser-probe", "--bogus"]).is_err());
    assert!(p(&["--json", "__pane-browser-probe"]).is_err());
    assert!(!USAGE.contains("__pane"));
    let Ok(Cli::Help(usage)) = p(&["help"]) else {
        panic!("help didn't parse")
    };
    assert!(!usage.contains("__pane"));
}

#[test]
fn daemon_commands_parse() {
    let d = |args: &[&str]| match p(args) {
        Ok(Cli::Daemon(cmd)) => Ok(cmd),
        Ok(other) => panic!("{other:?}"),
        Err(e) => Err(e),
    };
    assert_eq!(d(&["daemon"]), Ok(DaemonCommand::Run));
    assert_eq!(d(&["daemon", "run"]), Ok(DaemonCommand::Run));
    assert_eq!(d(&["daemon", "status"]), Ok(DaemonCommand::Status));
    assert_eq!(
        d(&["daemon", "stop"]),
        Ok(DaemonCommand::Stop { force: false })
    );
    assert_eq!(
        d(&["daemon", "stop", "--force"]),
        Ok(DaemonCommand::Stop { force: true })
    );
    for bad in [
        &["daemon", "start"][..],
        &["daemon", "run", "--force"],
        &["daemon", "status", "x"],
        &["daemon", "stop", "--force", "--force"],
        &["daemon", "stop", "--bogus"],
        &["--json", "daemon", "status"],
    ] {
        let e = d(bad).unwrap_err();
        assert!(e.contains("fuxx daemon"), "{bad:?}: {e}");
    }
    assert!(USAGE.contains("daemon stop [--force]"));
}

#[test]
fn an_unknown_command_is_an_error_not_a_window() {
    let e = p(&["lss"]).unwrap_err();
    assert!(e.contains("unknown command: lss"), "{e}");
    assert!(e.contains("fuxx help"), "{e}");
    assert!(p(&["--frobnicate"]).is_err());
    assert!(p(&["--json"]).is_err());
}

#[test]
fn json_before_the_command_works_like_after() {
    let (r, json, _) = call(p(&["--json", "ls"]));
    assert_eq!(r.method, "session.list");
    assert!(json);
    match p(&["--json", "send", "s4", "--", "--enter"]).unwrap() {
        Cli::Call {
            command,
            request,
            json,
            ..
        } => {
            assert_eq!(command, "send");
            assert!(json);
            assert_eq!(request.params["text"], "--enter");
        }
        _ => panic!("not a call"),
    }
}

#[test]
fn ls_and_caller() {
    let (r, json, _) = call(p(&["ls", "--json"]));
    assert_eq!(r.method, "session.list");
    assert!(json);
    assert_eq!(r.params["caller"], 3);
}

#[test]
fn send_with_and_without_target() {
    let (r, _, _) = call(p(&["send", "hi"]));
    assert_eq!(
        (r.method.as_str(), &r.params["text"], &r.params["enter"]),
        ("session.send", &"hi".into(), &false.into())
    );
    assert!(r.params["target"].is_null());
    let (r, _, _) = call(p(&["send", "s4", "hi there", "--enter"]));
    assert_eq!(
        (&r.params["target"], &r.params["enter"]),
        (&"s4".into(), &true.into())
    );
}

#[test]
fn key_target_only_when_not_a_key() {
    let (r, _, _) = call(p(&["key", "ctrl-c", "enter"]));
    assert!(r.params["target"].is_null());
    assert_eq!(r.params["keys"], serde_json::json!(["ctrl-c", "enter"]));
    let (r, _, _) = call(p(&["key", "#2", "up"]));
    assert_eq!(r.params["target"], "#2");
}

#[test]
fn new_and_wait_options() {
    let (r, _, _) = call(p(&[
        "new",
        "--preset",
        "claude",
        "--split",
        "right",
        "--background",
    ]));
    assert_eq!(r.method, "session.new");
    assert_eq!(
        (
            &r.params["preset"],
            &r.params["split"],
            &r.params["background"]
        ),
        (&"claude".into(), &"right".into(), &true.into())
    );
    let (r, _, stream) = call(p(&["wait", "--any", "--for", "done", "--timeout", "30"]));
    assert!(stream);
    assert_eq!(
        (&r.params["any"], &r.params["for"], &r.params["timeout_ms"]),
        (&true.into(), &"done".into(), &30000.into())
    );
    assert!(p(&["new", "--split", "sideways"]).is_err());
    assert!(p(&["send"]).is_err());
}

#[test]
fn new_tab_opens_in_a_terminal_s_pane() {
    let (r, _, _) = call(p(&["new", "--tab", "--of", "s2"]));
    assert_eq!(r.method, "session.new");
    assert_eq!(
        (&r.params["tab"], &r.params["of"], &r.params["split"]),
        (&true.into(), &"s2".into(), &Value::Null)
    );
    // Without --of: the caller's pane (or the focused one).
    let (r, _, _) = call(p(&["new", "--tab"]));
    assert_eq!(r.params["tab"], true);
    assert!(p(&["new", "--tab", "--split", "right"]).is_err());
    assert!(p(&["new", "--of", "s2"]).is_err());
    // Plain: no tab.
    let (r, _, _) = call(p(&["new"]));
    assert_eq!(r.params["tab"], false);
}

#[test]
fn new_ssh_parses_and_conflicts() {
    let (r, _, _) = call(p(&["new", "--ssh", "dev", "--tmux", "--name", "box"]));
    assert_eq!(r.method, "session.new");
    assert_eq!(
        r.params["ssh"],
        serde_json::json!({"host": "dev", "tmux": true})
    );
    assert_eq!(r.params["name"], "box");
    let (r, _, _) = call(p(&[
        "new",
        "--ssh",
        "me@dev",
        "--split",
        "down",
        "--of",
        "s2",
        "--background",
    ]));
    assert_eq!(
        r.params["ssh"],
        serde_json::json!({"host": "me@dev", "tmux": false})
    );
    assert_eq!(
        (&r.params["split"], &r.params["of"], &r.params["background"]),
        (&"down".into(), &"s2".into(), &true.into())
    );
    // No --ssh: no ssh key at all.
    let (r, _, _) = call(p(&["new"]));
    assert!(r.params.get("ssh").is_none());
    for clash in ["--folder", "--preset", "--run"] {
        let e = p(&["new", "--ssh", "dev", clash, "x"]).unwrap_err();
        assert!(e.contains(clash) && e.contains("--ssh"), "{e}");
    }
    let e = p(&["new", "--tmux"]).unwrap_err();
    assert!(e.contains("--tmux needs --ssh"), "{e}");
}

#[test]
fn ls_shows_the_host_of_an_ssh_session_only() {
    use serde_json::json;
    let line = |v: Value| cli_render_ls(&v);
    assert_eq!(
        line(json!({"id": "s4", "number": 2, "status": "idle", "name": "dev", "ssh": "me@dev"})),
        "s4  #2  idle  dev  [ssh:me@dev]"
    );
    assert_eq!(
        line(json!({"id": "s4", "number": 2, "status": "idle", "name": "dev"})),
        "s4  #2  idle  dev"
    );
}

fn cli_render_ls(v: &Value) -> String {
    render("ls", &json!([v]), false)
}

#[test]
fn exit_codes() {
    assert_eq!(
        (
            exit_code("refused"),
            exit_code("timeout"),
            exit_code("bad_request"),
            exit_code("unavailable")
        ),
        (1, 124, 2, 3)
    );
}

#[test]
fn more_commands_and_bad_usage() {
    let (r, _, _) = call(p(&["wait", "--timeout", "1.5"]));
    assert_eq!(r.params["timeout_ms"], 1500);
    let (r, _, _) = call(p(&["progress", "s2", "40", "--label", "build"]));
    assert_eq!(
        (&r.params["target"], &r.params["percent"]),
        (&"s2".into(), &40.into())
    );
    let (r, _, _) = call(p(&["note", "--clear"]));
    assert!(r.params["text"].is_null());
    assert!(p(&["progress", "101"]).is_err());
    assert!(p(&["ls", "extra"]).is_err());
    assert!(p(&["send", "hi", "--bogus"]).is_err());
    assert!(matches!(p(&["help"]), Ok(Cli::Help(u)) if u.contains("equalize")));
    // The `wait --text` echo caveat and the `ls` markers are explained.
    assert!(matches!(p(&["help"]), Ok(Cli::Help(u))
            if u.contains("echo ALL''DONE") && u.contains("$((1+1))DONE")
                && u.contains("#N* focused, #N+ on screen")));
}

#[test]
fn ls_marks_focus_and_shows_note_and_progress() {
    let row = |extra: Value| {
        let mut s = json!({"id": "s4", "number": 2, "status": "working", "name": "api"});
        for (k, v) in extra.as_object().unwrap() {
            s[k] = v.clone();
        }
        render("ls", &json!([s]), false)
    };
    assert_eq!(
        row(json!({"focused": true, "on_screen": true})),
        "s4  #2*  working  api"
    );
    assert_eq!(
        row(json!({"focused": false, "on_screen": true})),
        "s4  #2+  working  api"
    );
    assert_eq!(
        row(json!({"focused": false, "on_screen": false, "note": null, "progress": null})),
        "s4  #2  working  api"
    );
    assert_eq!(
        row(json!({"progress": {"percent": 40, "label": "tests"}, "note": "building"})),
        "s4  #2  working  api  40% tests · building"
    );
    assert_eq!(
        row(json!({"progress": {"percent": 40, "label": null}})),
        "s4  #2  working  api  40%"
    );
    assert_eq!(
        row(json!({"note": "building"})),
        "s4  #2  working  api  building"
    );
    // Lost with the background service: said instead of the (frozen) status.
    assert_eq!(row(json!({"live": false})), "s4  #2  lost  api");
    assert_eq!(row(json!({"live": true})), "s4  #2  working  api");
}

#[test]
fn render_text_output() {
    let ls = json!([{"id": 4, "number": 2, "status": "waiting", "name": "api", "project": "/x/api", "preset": "claude"}]);
    assert_eq!(
        render("ls", &ls, false),
        "s4  #2  waiting  api  [/x/api]  (claude)"
    );
    assert_eq!(render("new", &json!({"id": 5}), false), "s5");
    assert_eq!(render("status", &json!("done"), false), "done");
    assert_eq!(render("send", &json!({}), false), "");
    assert_eq!(render("ping", &json!({"pong": true}), false), "pong");
    assert_eq!(
        render("ping", &json!({"pong": true}), true),
        r#"{"pong":true}"#
    );
    assert_eq!(render("ls", &ls, true), ls.to_string());
    let ev = json!({"event": "status", "session": {"id": 4, "number": 2, "name": "api"}, "from": "working", "to": "waiting", "ts": 43_263_000u64});
    let line = render("events", &ev, false);
    assert!(line.ends_with("  s4 #2 api  working → waiting"), "{line}");
    // An agent tab's event has no number.
    let agent = json!({"event": "status.changed", "session": {"id": "a1", "name": "Fix the build"}, "from": "working", "to": "waiting", "ts": 0});
    let line = render("events", &agent, false);
    assert!(
        line.ends_with("  a1 Fix the build  working → waiting"),
        "{line}"
    );
    let note = json!({"event": "notification", "title": "fuxx — api", "body": "Needs your input", "ts": 0});
    assert!(
        render("events", &note, false).ends_with("  notification fuxx — api: Needs your input"),
        "{note}"
    );
    let bare = json!({"event": "notification", "body": "hi", "ts": 0});
    assert!(render("events", &bare, false).ends_with("  notification hi"));
    let titled = json!({"event": "title.changed", "title": "vim", "ts": 0});
    assert!(render("events", &titled, false).ends_with("  title.changed vim"));
}

#[test]
fn clock_uses_the_utc_offset_and_wraps() {
    let ms = 43_263_000u64; // 12:01:03 UTC
    assert_eq!(clock_hms(ms, 0), "12:01:03");
    assert_eq!(clock_hms(ms, 7 * 3600), "19:01:03");
    assert_eq!(clock_hms(ms + 8 * 3600 * 1000, 7 * 3600), "03:01:03");
    assert_eq!(clock_hms(ms, -13 * 3600), "23:01:03");
}

#[test]
fn double_dash_ends_options() {
    let (r, _, _) = call(p(&["send", "--", "--resume"]));
    assert_eq!(r.params["text"], "--resume");
    let (r, _, _) = call(p(&["answer", "s4", "--", "-1"]));
    assert_eq!(
        (&r.params["target"], &r.params["text"]),
        (&"s4".into(), &"-1".into())
    );
    assert!(p(&["send", "--resume"]).is_err());
}

#[test]
fn browser_commands_parse() {
    let browser = |args: &[&str]| {
        let mut all = vec!["browser"];
        all.extend_from_slice(args);
        p(&all)
    };
    match browser(&["snapshot", "--json"]).unwrap() {
        Cli::Call {
            command,
            json,
            stream,
            ..
        } => assert_eq!((command, json, stream), ("browser snapshot", true, false)),
        other => panic!("{other:?}"),
    }
    let (_, json, _) = call(p(&["--json", "browser", "url"]));
    assert!(json);
    // Text that looks like an option goes after --.
    let (r, _, _) = call(browser(&["fill", "e5", "--", "--x"]));
    assert_eq!(r.params["text"], "--x");
    for (args, why) in [
        (&[][..], "needs a command"),
        (&["forward"], "unknown command"),
        (&["open"], "URL"),
        (&["open", "a", "b"], "URL"),
        (&["click"], "REF"),
        (&["fill", "e5"], "REF TEXT"),
        (&["press"], "KEY"),
        (&["eval"], "JS"),
        (&["snapshot", "extra"], "takes no arguments"),
        (&["close", "s2"], "takes no arguments"),
        (&["screenshot", "a.png", "b.png"], "PATH"),
        (&["wait"], "--text or --selector"),
        (&["wait", "--text", "a", "--timeout", "soon"], "--timeout"),
        (&["wait", "--text", "a", "--timeout", "-1"], "--timeout"),
        (&["open", "x", "--bogus"], "--bogus"),
        (&["url", "--session"], "--session needs a value"),
        (&["read", "--text", "a"], "--text"),
        (&["comments", "3"], "takes no arguments"),
        (&["comments", "--resolve", "x"], "--resolve"),
        (&["read", "--resolve", "3"], "--resolve"),
    ] {
        let e = browser(args).unwrap_err();
        assert!(e.contains(why), "{args:?}: {e}");
    }
    let Ok(Cli::Help(usage)) = p(&["help"]) else {
        panic!("help didn't parse")
    };
    for line in [
        "browser open URL",
        "browser snapshot",
        "click REF",
        "fill REF TEXT",
        "press KEY",
        "browser eval JS",
        "browser wait (--text T | --selector S) [--timeout SECS]",
        "browser screenshot [PATH]",
        "browser comments [--resolve N]",
        "--session TARGET",
    ] {
        assert!(usage.contains(line), "{line}");
    }
}

#[test]
fn browser_requests_map_to_methods() {
    use serde_json::json;
    let cases: Vec<(Vec<&str>, &str, Value)> = vec![
        (
            vec!["open", "localhost:3000"],
            "browser.open",
            json!({"url": "localhost:3000", "caller": 3}),
        ),
        (
            vec!["open", "example.com", "--session", "s2"],
            "browser.open",
            json!({"url": "example.com", "target": "s2", "caller": 3}),
        ),
        (vec!["snapshot"], "browser.snapshot", json!({"caller": 3})),
        (
            vec!["click", "e3", "--session=#2"],
            "browser.click",
            json!({"ref": "e3", "target": "#2", "caller": 3}),
        ),
        (
            vec!["fill", "e5", "hello world"],
            "browser.fill",
            json!({"ref": "e5", "text": "hello world", "caller": 3}),
        ),
        (
            vec!["press", "Enter"],
            "browser.press",
            json!({"key": "Enter", "caller": 3}),
        ),
        (vec!["read"], "browser.read", json!({"caller": 3})),
        (
            vec!["eval", "document.title"],
            "browser.eval",
            json!({"js": "document.title", "caller": 3}),
        ),
        (
            vec!["wait", "--text", "Welcome", "--timeout", "2.5"],
            "browser.wait",
            json!({"text": "Welcome", "timeout_ms": 2500, "caller": 3}),
        ),
        (
            vec!["wait", "--selector", "#go"],
            "browser.wait",
            json!({"selector": "#go", "caller": 3}),
        ),
        (
            vec!["screenshot"],
            "browser.screenshot",
            json!({"caller": 3}),
        ),
        (
            vec!["screenshot", "/tmp/page.png"],
            "browser.screenshot",
            json!({"path": "/tmp/page.png", "caller": 3}),
        ),
        (vec!["url"], "browser.url", json!({"caller": 3})),
        (vec!["back"], "browser.back", json!({"caller": 3})),
        (vec!["reload"], "browser.reload", json!({"caller": 3})),
        (
            vec!["close", "--session", "api"],
            "browser.close",
            json!({"target": "api", "caller": 3}),
        ),
        (vec!["comments"], "browser.comments", json!({"caller": 3})),
        (
            vec!["comments", "--resolve", "3", "--session", "s2"],
            "browser.comments",
            json!({"resolve": 3, "target": "s2", "caller": 3}),
        ),
    ];
    for (args, method, want) in cases {
        let mut all = vec!["browser"];
        all.extend_from_slice(&args);
        let (r, json, stream) = call(p(&all));
        assert_eq!(r.method, method, "{args:?}");
        assert_eq!(r.params, want, "{args:?}");
        assert!(!json && !stream, "{args:?}");
    }
    // One command per method `system.version` lists.
    let methods: Vec<&str> = BROWSER_COMMANDS.iter().map(|(_, m)| *m).collect();
    assert_eq!(methods, fuxx_wire::scripting::BROWSER_METHODS);
}

#[test]
fn page_text_prints_without_control_sequences() {
    use serde_json::json;
    let hostile = "a\x1b]0;pwned\x07b\x1b[2Jc\x1b]9;rung\x07d\u{9b}31me\x7ff\tg\nh";
    assert_eq!(plain_text(hostile), "a]0;pwnedb[2Jc]9;rungd31mef\tg\nh");
    assert_eq!(plain_text("naïve — 日本"), "naïve — 日本");
    let page = json!({"url": hostile, "title": hostile});
    for command in ["browser open", "browser url"] {
        let out = render(command, &page, false);
        assert!(
            !out.contains(['\x1b', '\x07', '\u{9b}', '\x7f']),
            "{command}"
        );
    }
    let read = render("browser read", &json!({"text": hostile}), false);
    assert_eq!(read, plain_text(hostile));
    let eval = render("browser eval", &json!({"value": hostile}), false);
    assert!(!eval.contains(['\x1b', '\x07', '\u{9b}', '\x7f']), "{eval}");
    let snap = json!({"url": hostile, "title": hostile,
            "nodes": [{"role": "button", "name": hostile, "ref": "e1"}]});
    let out = render("browser snapshot", &snap, false);
    assert!(!out.contains(['\x1b', '\x07', '\u{9b}', '\x7f']), "{out}");
    // JSON stays exact.
    assert_eq!(
        render("browser read", &json!({"text": hostile}), true),
        json!({"text": hostile}).to_string()
    );
}

#[test]
fn browser_replies_print_as_text() {
    use serde_json::json;
    let page = json!({"url": "http://localhost:3000/", "title": "App"});
    for command in ["browser open", "browser back", "browser reload"] {
        assert_eq!(
            render(command, &page, false),
            "url: http://localhost:3000/\ntitle: App"
        );
    }
    assert_eq!(
        render(
            "browser url",
            &json!({"url": "https://a.b/", "title": "", "loading": true}),
            false
        ),
        "url: https://a.b/\nloading"
    );
    let snapshot = json!({
        "url": "http://localhost:3000/",
        "title": "App",
        "nodes": [{"role": "button", "name": "Go", "ref": "e1"}],
    });
    let outline =
        fuxx_browser::scripts::render_outline(&serde_json::from_value(snapshot.clone()).unwrap());
    assert_eq!(render("browser snapshot", &snapshot, false), outline);
    assert!(outline.contains("[e1] button \"Go\""), "{outline}");
    assert_eq!(
        render("browser read", &json!({"text": "Hello\nworld"}), false),
        "Hello\nworld"
    );
    assert_eq!(
        render("browser eval", &json!({"value": {"a": [1, 2]}}), false),
        "{\n  \"a\": [\n    1,\n    2\n  ]\n}"
    );
    assert_eq!(
        render("browser eval", &json!({"value": "x"}), false),
        "\"x\""
    );
    assert_eq!(
        render("browser eval", &json!({"value": null}), false),
        "null"
    );
    assert_eq!(
        render("browser screenshot", &json!({"path": "/tmp/s.png"}), false),
        "/tmp/s.png"
    );
    let comments = json!({"comments": [
        {"number": 2, "intent": "fix", "words": "cut\u{1b}[2J off\nhere", "page": "http://localhost:3000/", "text": "Element: #go"},
        {"number": 3, "intent": "approve", "words": "", "page": "http://localhost:3000/", "text": "Element: #ok"},
    ]});
    assert_eq!(
        render("browser comments", &comments, false),
        "2. Fix: cut[2J off\n   here\n   Element: #go\n3. Approve\n   Element: #ok"
    );
    assert_eq!(
        render("browser comments", &json!({"comments": []}), false),
        "no comments on this page"
    );
    for quiet in [
        "browser click",
        "browser fill",
        "browser press",
        "browser wait",
        "browser close",
    ] {
        assert_eq!(render(quiet, &json!({}), false), "", "{quiet}");
    }
    assert_eq!(render("browser url", &page, true), page.to_string());
}

#[test]
fn command_table() {
    use serde_json::json;
    // (args, method, expected params; keys listed as null must be absent or null)
    let cases: Vec<(Vec<&str>, &str, Value)> = vec![
        (
            vec![
                "new", "--folder", "D", "--run", "CMD", "--name", "N", "--split", "down", "--of",
                "s2",
            ],
            "session.new",
            json!({"folder": "D", "preset": null, "run": "CMD", "name": "N", "split": "down", "of": "s2", "tab": false, "background": false, "caller": 3}),
        ),
        (
            vec!["read", "--lines", "5"],
            "session.read",
            json!({"lines": 5, "all": false, "caller": 3}),
        ),
        (
            vec!["read", "--all"],
            "session.read",
            json!({"lines": null, "all": true, "caller": 3}),
        ),
        (
            vec!["read", "--lines=7"],
            "session.read",
            json!({"lines": 7, "all": false, "caller": 3}),
        ),
        (
            vec!["answer", "s4", "y", "--force"],
            "session.answer",
            json!({"target": "s4", "text": "y", "force": true, "caller": 3}),
        ),
        (
            vec!["rename", ""],
            "session.rename",
            json!({"target": null, "name": "", "caller": 3}),
        ),
        (
            vec!["rename", "s4", "api"],
            "session.rename",
            json!({"target": "s4", "name": "api", "caller": 3}),
        ),
        (
            vec!["notify", "--title", "T", "body"],
            "notify",
            json!({"title": "T", "body": "body", "caller": 3}),
        ),
        (
            vec!["paste"],
            "session.paste",
            json!({"text": null, "caller": 3}),
        ),
        (
            vec!["close"],
            "session.close",
            json!({"target": null, "caller": 3}),
        ),
        (
            vec!["close", "s1"],
            "session.close",
            json!({"target": "s1", "caller": 3}),
        ),
        (
            vec!["focus"],
            "session.focus",
            json!({"target": null, "caller": 3}),
        ),
        (
            vec!["focus", "#2"],
            "session.focus",
            json!({"target": "#2", "caller": 3}),
        ),
        (
            vec!["equalize"],
            "pane.equalize",
            json!({"target": null, "caller": 3}),
        ),
        (
            vec!["equalize", "api"],
            "pane.equalize",
            json!({"target": "api", "caller": 3}),
        ),
        (
            vec!["wait", "s4", "--text", "PASS"],
            "session.wait",
            json!({"target": "s4", "any": false, "text": "PASS", "caller": 3}),
        ),
        (
            vec!["key", "s4", "up"],
            "session.key",
            json!({"target": "s4", "keys": ["up"], "caller": 3}),
        ),
        (
            vec!["key", "enter"],
            "session.key",
            json!({"target": null, "keys": ["enter"], "caller": 3}),
        ),
        (
            vec!["note", "hi"],
            "session.note",
            json!({"target": null, "text": "hi", "caller": 3}),
        ),
        (
            vec!["note", "s4", "hi"],
            "session.note",
            json!({"target": "s4", "text": "hi", "caller": 3}),
        ),
        (
            vec!["note", "--clear"],
            "session.note",
            json!({"text": null, "caller": 3}),
        ),
        (
            vec!["progress", "40"],
            "session.progress",
            json!({"target": null, "percent": 40, "caller": 3}),
        ),
        (
            vec!["progress", "s4", "40", "--label", "x"],
            "session.progress",
            json!({"target": "s4", "percent": 40, "label": "x", "caller": 3}),
        ),
        (
            vec!["progress", "--clear"],
            "session.progress",
            json!({"percent": null, "caller": 3}),
        ),
    ];
    for (args, method, want) in cases {
        let (r, _, _) = call(p(&args));
        assert_eq!(r.method, method, "{args:?}");
        let got = r.params.as_object().unwrap();
        for (k, v) in want.as_object().unwrap() {
            assert_eq!(&r.params[k.as_str()], v, "{args:?} key {k}");
        }
        // No stray keys beyond the expected ones (null-valued ones may be absent).
        for k in got.keys() {
            assert!(want.get(k).is_some(), "{args:?} has unexpected key {k}");
        }
    }
    let (_, json, _) = call(p(&["send", "x", "--json", "--enter"]));
    assert!(json);
}

#[test]
fn events_print_as_the_cli_expects() {
    use fuxx_term::status::Status;
    use fuxx_wire::events::{Event, EventSession, Subject, event_json};
    const S4: EventSession = EventSession {
        subject: Subject::Terminal(4),
        number: Some(2),
        name: "api",
    };
    let line = |e: Event, s: Option<&EventSession>| {
        render("events", &event_json(&e, s, 43_263_000), false)
    };
    let status = line(
        Event::StatusChanged {
            from: Status::Working,
            to: Status::Waiting,
        },
        Some(&S4),
    );
    assert!(
        status.ends_with("  s4 #2 api  working → waiting"),
        "{status}"
    );
    let opened = line(Event::Opened, Some(&S4));
    assert!(opened.ends_with("  s4 #2 api  session.opened"), "{opened}");
    let note = line(
        Event::Notification {
            title: "build",
            body: "done",
        },
        None,
    );
    assert!(note.ends_with("  notification build: done"), "{note}");
}

#[test]
fn a_met_wait_prints_its_id() {
    use fuxx_wire::events::{Outcome, Subject, wait_reply};
    let met = wait_reply(Outcome::Met(Subject::Terminal(4))).unwrap();
    assert_eq!(render("wait", &met, false), "s4");
}
