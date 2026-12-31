//! The helper as fuxx runs it, on a Chrome that is a script: it answers what comes down the pipe, and writes down
//! what it heard.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

const FAKE: &str = r#"#!/bin/bash
for arg in "$@"; do case "$arg" in --user-data-dir=*) dir="${arg#*=}";; esac; done
printf '%s\n' "$@" > "$dir/args"
echo $$ > "$dir/pid"
n=0
while IFS= read -r -d '' line <&3; do
  printf '%s\n' "$line" >> "$dir/heard"
  id=$(printf '%s' "$line" | sed -E 's/.*"id":([0-9]+).*/\1/')
  session=$(printf '%s' "$line" | sed -nE 's/.*"sessionId":"([^"]*)".*/\1/p')
  case "$line" in
    *attachToBrowserTarget*) n=$((n+1)); printf '{"id":%s,"result":{"sessionId":"R%s"}}\0' "$id" "$n" >&4;;
    *Browser.close*) exit 0;;
    *Crash.now*) exit 1;;
    *) printf '{"id":%s,"sessionId":"%s","result":{"on":"%s"}}\0' "$id" "$session" "$session" >&4;;
  esac
done
"#;

struct Running {
    helper: Child,
    fuxx: Option<BufReader<UnixStream>>,
    dir: PathBuf,
}

impl Running {
    fn start(name: &str) -> Running {
        let dir = fuxx_base::test_temp::dir(&format!("chromium-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        let chrome = dir.join("chrome");
        std::fs::write(&chrome, FAKE).unwrap();
        std::fs::set_permissions(&chrome, PermissionsExt::from_mode(0o755)).unwrap();
        let (fuxx, theirs) = UnixStream::pair().unwrap();
        fuxx.set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let helper = Command::new(env!("CARGO_BIN_EXE_fuxx-chromium"))
            .args(["run", "--scale", "2", "--chrome"])
            .arg(&chrome)
            .arg("--profile")
            .arg(&dir)
            .stdin(Stdio::from(OwnedFd::from(theirs)))
            .spawn()
            .unwrap();
        let fuxx = Some(BufReader::new(fuxx));
        Running { helper, fuxx, dir }
    }

    fn say(&mut self, line: Value) {
        let fuxx = self.fuxx.as_mut().unwrap().get_mut();
        writeln!(fuxx, "{line}").unwrap();
    }

    fn hear(&mut self) -> Value {
        let mut line = String::new();
        self.fuxx.as_mut().unwrap().read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("{line:?}"))
    }

    fn door(&mut self) -> String {
        self.say(json!({"fuxx": "door"}));
        self.hear()["door"].as_str().unwrap().to_string()
    }

    fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.join(name)).unwrap_or_default()
    }

    /// The ports the helper listens on.
    fn listening(&self) -> usize {
        let pid = self.helper.id().to_string();
        let out = Command::new("/usr/sbin/lsof")
            .args(["-nP", "-a", "-p", &pid, "-iTCP", "-sTCP:LISTEN", "-Fn"])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        text.lines().filter(|l| l.starts_with('n')).count()
    }

    /// Both have ended, within `limit`.
    fn ends(&mut self, limit: Duration) -> bool {
        let chrome: i32 = self.file("pid").trim().parse().unwrap();
        let start = Instant::now();
        while start.elapsed() < limit {
            let helper_gone = self.helper.try_wait().unwrap().is_some();
            if helper_gone && !fuxx_base::proc::alive(chrome) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.helper.kill();
        let _ = self.helper.wait();
    }
}

fn enter(door: &str) -> Result<WebSocket<TcpStream>, String> {
    let host = door.trim_start_matches("ws://").split('/').next().unwrap();
    let tcp = TcpStream::connect(host).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    match tungstenite::client(door, tcp) {
        Ok((ws, _)) => Ok(ws),
        Err(e) => Err(e.to_string()),
    }
}

fn asks(ws: &mut WebSocket<TcpStream>, line: Value) -> Value {
    ws.send(Message::text(line.to_string())).unwrap();
    let answer = ws.read().unwrap();
    serde_json::from_str(answer.to_text().unwrap()).unwrap()
}

#[test]
fn fuxx_speaks_to_a_chrome_without_a_window_or_a_port() {
    let mut running = Running::start("speaks");
    running.say(json!({"id": 1, "method": "A.a"}));
    assert_eq!(running.hear(), json!({"id": 1, "result": {"on": "R1"}}));
    let args = running.file("args");
    let has = |arg: &str| args.lines().any(|a| a == arg);
    assert!(
        has("--headless") && has("--remote-debugging-pipe"),
        "{args}"
    );
    assert!(has("--force-device-scale-factor=2"), "{args}");
    assert!(!args.contains("--remote-debugging-port"), "{args}");
}

#[test]
fn no_door_until_asked() {
    let mut running = Running::start("no-door");
    running.say(json!({"id": 1, "method": "A.a"}));
    running.hear();
    assert_eq!(running.listening(), 0);
    let door = running.door();
    assert!(door.starts_with("ws://127.0.0.1:"), "{door}");
    assert_eq!(door.rsplit('/').next().unwrap().len(), 64);
    assert_eq!(running.listening(), 1);
    assert_eq!(
        running.door(),
        door,
        "one door, however often it is asked for"
    );
}

#[test]
fn a_test_comes_in_by_the_door_beside_fuxx() {
    let mut running = Running::start("beside");
    let door = running.door();
    let mut test = enter(&door).unwrap();
    assert_eq!(
        asks(&mut test, json!({"id": 1, "method": "B.b"})),
        json!({"id": 1, "result": {"on": "R2"}})
    );
    running.say(json!({"id": 1, "method": "A.a"}));
    assert_eq!(running.hear(), json!({"id": 1, "result": {"on": "R1"}}));
    drop(test);
    // Its leaving changes nothing for fuxx.
    running.say(json!({"id": 2, "method": "A.a"}));
    assert_eq!(running.hear(), json!({"id": 2, "result": {"on": "R1"}}));
}

/// A page in any browser on this Mac may open a WebSocket to this Mac, and always says where it is from.
#[test]
fn a_web_page_is_refused_even_with_the_secret() {
    use tungstenite::client::IntoClientRequest;
    let mut running = Running::start("origin");
    let door = running.door();
    for page in ["https://a.test", "http://127.0.0.1:3000", "null"] {
        let mut request = door.as_str().into_client_request().unwrap();
        let headers = request.headers_mut();
        headers.insert("Origin", page.parse().unwrap());
        let refused = tungstenite::connect(request).map(|_| ()).unwrap_err();
        assert!(refused.to_string().contains("403"), "{page}: {refused}");
    }
    assert!(enter(&door).is_ok(), "a test, which has none, comes in");
}

#[test]
fn a_wrong_secret_is_refused() {
    let mut running = Running::start("secret");
    let door = running.door();
    let (host, _) = door.rsplit_once('/').unwrap();
    for wrong in [
        format!("{host}/"),
        format!("{host}/{}", "0".repeat(64)),
        format!("{door}0"),
    ] {
        let refused = enter(&wrong).map(|_| ()).unwrap_err();
        assert!(refused.contains("403"), "{refused}");
    }
    running.say(json!({"id": 1, "method": "A.a"}));
    running.hear();
    let attached = running
        .file("heard")
        .matches("attachToBrowserTarget")
        .count();
    assert_eq!(attached, 1, "Chrome only heard of fuxx");
}

#[test]
fn the_helper_goes_with_fuxx() {
    let mut running = Running::start("goes");
    running.say(json!({"id": 1, "method": "A.a"}));
    running.hear();
    running.fuxx = None;
    assert!(running.ends(Duration::from_secs(5)));
    assert!(
        running.file("heard").contains("Browser.close"),
        "Chrome is asked, so it keeps its logins"
    );
}

#[test]
fn the_helper_goes_with_chrome() {
    let mut running = Running::start("crash");
    running.say(json!({"id": 1, "method": "Crash.now"}));
    let mut rest = String::new();
    let read = running.fuxx.as_mut().unwrap().read_line(&mut rest).unwrap();
    assert_eq!(
        (read, rest.as_str()),
        (0, ""),
        "fuxx sees the end, and no answer"
    );
    assert!(running.ends(Duration::from_secs(5)));
}
