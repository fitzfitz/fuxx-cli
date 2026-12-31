use super::*;
use crate::mcp::server::{Out, Server};
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex, mpsc};

type Lines = Arc<Mutex<Vec<Value>>>;

/// A stand-in for fuxx: takes one connection, hands its request over, answers `reply` once `release` says so.
struct Fuxx {
    dir: std::path::PathBuf,
    asked: mpsc::Receiver<Value>,
    release: mpsc::Sender<()>,
}

/// A folder of its own with a socket in it, `s.sock`.
fn listening(name: &str) -> (std::path::PathBuf, UnixListener) {
    let dir = fuxx_base::test_temp::dir(name);
    std::fs::create_dir_all(&dir).unwrap();
    let listener = UnixListener::bind(dir.join("s.sock")).unwrap();
    (dir, listener)
}

impl Fuxx {
    fn new(name: &str, reply: Value) -> Self {
        let (dir, listener) = listening(name);
        let (tell, asked) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            let (conn, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&conn).read_line(&mut line).unwrap();
            tell.send(serde_json::from_str(&line).unwrap()).unwrap();
            let _ = released.recv();
            // The client may be gone by then.
            let _ = writeln!(&conn, "{reply}");
        });
        Self {
            dir,
            asked,
            release,
        }
    }

    fn tools(&self, every: Duration) -> TabTools {
        TabTools {
            link: Some(Link {
                socket: self.dir.join("s.sock"),
                secret: "s3cret".into(),
                wait: 540,
                browser: true,
            }),
            every,
        }
    }
}

impl Drop for Fuxx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn server(tools: TabTools) -> (Server, Lines) {
    let lines: Lines = Arc::default();
    let sink = lines.clone();
    let out: Out = Arc::new(move |v: &Value| sink.lock().unwrap().push(v.clone()));
    (Server::new(Arc::new(tools), out), lines)
}

fn ask(id: u64, meta: Value) -> Vec<u8> {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {
        "name": "ask_tab", "arguments": {"tab": "codex-1", "message": "hi"}, "_meta": meta,
    }})
    .to_string()
    .into_bytes()
}

/// Waits (5 s at most) until `lines` has `n` lines.
fn wait_for(lines: &Lines, n: usize) {
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while lines.lock().unwrap().len() < n && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn an_ask_goes_to_fuxx_with_the_tabs_secret_and_wait() {
    let fuxx = Fuxx::new("tab-tools-ask", json!({"result": {"text": "42"}}));
    let (mut server, lines) = server(fuxx.tools(TICK));
    server.line(&ask(1, json!({})));
    let asked = fuxx.asked.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(asked["method"], "tab.ask");
    assert_eq!(
        asked["params"],
        json!({"tab": "codex-1", "message": "hi", "secret": "s3cret", "wait": 540})
    );
    fuxx.release.send(()).unwrap();
    server.finish(Duration::from_secs(5));
    let lines = lines.lock().unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["result"]["content"][0]["text"], "42");
    assert_eq!(lines[0]["result"]["isError"], false);
}

#[test]
fn a_step_on_a_page_goes_to_fuxx_the_same_way() {
    let fuxx = Fuxx::new("tab-tools-page", json!({"result": {}}));
    let (mut server, lines) = server(fuxx.tools(TICK));
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
        "name": "browser_do", "arguments": {"act": "click", "ref": "e3"}}});
    server.line(call.to_string().as_bytes());
    let asked = fuxx.asked.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(asked["method"], "browser.click");
    assert_eq!(
        asked["params"],
        json!({"ref": "e3", "secret": "s3cret", "wait": 540})
    );
    fuxx.release.send(()).unwrap();
    server.finish(Duration::from_secs(5));
    let lines = lines.lock().unwrap();
    assert_eq!(
        lines[0]["result"]["content"][0]["text"],
        "nothing on the page changed"
    );
}

/// The person has the page and the agent gives up waiting: fuxx hears it hang up, and doesn't do the step after all.
#[test]
fn a_step_given_up_hangs_up_on_fuxx() {
    for page in [true, false] {
        let (dir, listener) = listening(if page {
            "given-up-page"
        } else {
            "given-up-ask"
        });
        let tools = TabTools {
            link: Some(Link {
                socket: dir.join("s.sock"),
                secret: "s3cret".into(),
                wait: 540,
                browser: true,
            }),
            every: TICK,
        };
        let (mut server, lines) = server(tools);
        let call = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {
            "name": "browser_do", "arguments": {"act": "click", "ref": "e3"}}});
        match page {
            true => server.line(call.to_string().as_bytes()),
            false => server.line(&ask(7, json!({}))),
        }
        let (stream, _) = listener.accept().unwrap();
        let mut fuxx = BufReader::new(stream);
        let mut line = String::new();
        fuxx.read_line(&mut line).unwrap();
        server.line(
            br#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":7}}"#,
        );
        // Until it hangs up; that it doesn't is known only by waiting.
        let wait = Duration::from_millis(if page { 10_000 } else { 300 });
        fuxx.get_ref().set_read_timeout(Some(wait)).unwrap();
        line.clear();
        let hung_up = matches!(fuxx.read_line(&mut line), Ok(0));
        assert_eq!(hung_up, page, "only a step on a page is let go");
        drop(fuxx);
        server.finish(Duration::from_secs(5));
        assert!(lines.lock().unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// The switch is looked at when the tab opens: its server is told, or it isn't.
#[test]
fn a_tab_without_the_browser_tools_has_none() {
    let server = |browser| {
        let paths = (Path::new("/a/fuxx"), Path::new("/a/s.sock"));
        tool_server(paths.0, paths.1, "s3cret", Duration::from_secs(60), browser)
    };
    for on in [true, false] {
        let env = server(on).env;
        let var = |name: &str| env.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
        let tools = TabTools {
            link: Link::read(var),
            every: TICK,
        };
        assert_eq!(
            tools.list().as_array().unwrap().len(),
            if on { 5 } else { 3 }
        );
        assert_eq!(tools.instructions().contains("browser_do"), on);
        if !on {
            let no = tools.call("browser_do", &json!({"act": "back"}), &Call::ALONE);
            assert_eq!(no.unwrap_err().1, "unknown tool: browser_do");
        }
    }
}

#[test]
fn a_long_ask_ticks_only_for_a_client_that_asked() {
    let fuxx = Fuxx::new("tab-tools-tick", json!({"result": {"text": "done"}}));
    let (mut asked_for, lines) = server(fuxx.tools(Duration::from_millis(5)));
    asked_for.line(&ask(1, json!({"progressToken": "t9"})));
    wait_for(&lines, 2);
    fuxx.release.send(()).unwrap();
    asked_for.finish(Duration::from_secs(5));
    let lines = lines.lock().unwrap();
    assert_eq!(lines[0]["method"], "notifications/progress");
    assert_eq!(
        lines[0]["params"],
        json!({"progressToken": "t9", "progress": 1})
    );
    assert_eq!(lines[1]["params"]["progress"], 2);
    assert_eq!(lines.last().unwrap()["id"], 1);

    let fuxx = Fuxx::new("tab-tools-no-tick", json!({"result": {"text": "done"}}));
    let (mut plain, lines) = server(fuxx.tools(Duration::from_millis(5)));
    plain.line(&ask(1, json!({})));
    std::thread::sleep(Duration::from_millis(50));
    fuxx.release.send(()).unwrap();
    plain.finish(Duration::from_secs(5));
    assert_eq!(lines.lock().unwrap().len(), 1);
}

#[test]
fn a_cancelled_ask_gets_no_reply_and_no_more_ticks() {
    let fuxx = Fuxx::new("tab-tools-cancel", json!({"result": {"text": "late"}}));
    let (mut server, lines) = server(fuxx.tools(Duration::from_millis(5)));
    server.line(&ask(3, json!({"progressToken": 1})));
    wait_for(&lines, 1);
    server
        .line(br#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":3}}"#);
    // A tick may be on its way out as the cancel comes in.
    std::thread::sleep(Duration::from_millis(20));
    let ticks = lines.lock().unwrap().len();
    std::thread::sleep(Duration::from_millis(40));
    fuxx.release.send(()).unwrap();
    server.finish(Duration::from_secs(5));
    let lines = lines.lock().unwrap();
    assert_eq!(lines.len(), ticks);
    assert!(
        lines
            .iter()
            .all(|l| l["method"] == "notifications/progress")
    );
}

#[test]
fn a_refusal_is_a_tool_error_in_its_own_words() {
    let fuxx = Fuxx::new(
        "tab-tools-refused",
        json!({"error": {"code": "refused", "message": "too many asks this turn (10 at most)"}}),
    );
    fuxx.release.send(()).unwrap();
    let got = fuxx
        .tools(TICK)
        .call(
            "ask_tab",
            &json!({"tab": "a", "message": "b"}),
            &Call::ALONE,
        )
        .unwrap();
    assert_eq!(got["isError"], true);
    assert_eq!(
        got["content"][0]["text"],
        "too many asks this turn (10 at most)"
    );
}

#[test]
fn what_never_reaches_fuxx() {
    let lost = TabTools {
        link: None,
        every: TICK,
    };
    let call = |name, args| lost.call(name, &args, &Call::ALONE);
    assert_eq!(call("list_tabs", json!(null)).unwrap()["isError"], true);
    let bad = call("ask_tab", json!({"tab": "a"})).unwrap();
    assert_eq!(bad["content"][0]["text"], "ask_tab needs a `message`");
    assert_eq!(call("send", json!({})).unwrap_err().0, -32602);
    // The spec's probe before `initialize`: refused, so a client falls back to the handshake.
    let (mut server, lines) = server(lost);
    server.line(br#"{"jsonrpc":"2.0","id":0,"method":"server/discover"}"#);
    server.line(br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}"#);
    server.line(br#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
    let lines = lines.lock().unwrap();
    assert_eq!(lines[0]["error"]["code"], -32601);
    assert_eq!(
        lines[1]["result"]["instructions"],
        fuxx_calls::tools::INSTRUCTIONS
    );
    assert_eq!(lines[2]["result"]["tools"].as_array().unwrap().len(), 3);
}

#[test]
fn the_server_an_agent_is_given_reads_back_as_this_link() {
    let made = tool_server(
        Path::new("/Applications/fuxx.app/Contents/MacOS/fuxx"),
        Path::new("/tmp/f.sock"),
        "s3cret",
        Duration::from_secs(540),
        true,
    );
    assert_eq!(made.name, "fuxx_tabs");
    assert_eq!(made.args, ["tab-tools"]);
    // The agent waits a little longer than fuxx does, so fuxx's own words always come first.
    assert_eq!(made.call_limit, Duration::from_secs(570));
    assert!(!made.command.contains("s3cret") && !made.args.join(" ").contains("s3cret"));
    let var = |name: &str| {
        let (_, v) = made.env.iter().find(|(k, _)| k == name)?;
        Some(v.clone())
    };
    let link = Link::read(var).unwrap();
    assert_eq!(
        (link.socket, link.secret.as_str(), link.wait),
        ("/tmp/f.sock".into(), "s3cret", 540)
    );
    assert!(Link::read(|_| None).is_none());
}
