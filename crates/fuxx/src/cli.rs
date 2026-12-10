//! The `fuxx <command>` command line, without any I/O: arguments → protocol request, and a
//! reply → the text a person (or `--json`) sees. The socket client in `main.rs` does the I/O.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

use crate::browser_js::render_outline;
use crate::keys::key_bytes;
use fuxx_wire::scripting::Request;

/// What the command line asks for.
#[derive(Debug)]
pub enum Cli {
    /// Open the app window.
    Gui,
    /// Run as an MCP server on stdio.
    Mcp,
    /// Print this usage text.
    Help(String),
    /// M10c spike (hidden): drive an off-screen web view end to end, print one JSON line, exit.
    BrowserProbe,
    /// M11b spike (hidden): a web view inside an off-screen GPUI window, one JSON line, exit.
    PaneBrowserProbe,
    /// `fuxx daemon ...`: the background service that keeps sessions (M10a).
    Daemon(DaemonCommand),
    /// Send one request. `stream`: read lines until the reply line or the end (`events`, `wait`).
    Call {
        /// The command word (`ls`, `wait`, …), for `render`.
        command: &'static str,
        request: Request,
        json: bool,
        stream: bool,
    },
}

/// What `fuxx daemon` is asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonCommand {
    /// Serve in the foreground (`fuxx daemon` or `fuxx daemon run`).
    Run,
    /// Print pid, version, protocol, uptime and session count.
    Status,
    /// Exit; refused while sessions live unless `force`, which hangs them up.
    Stop { force: bool },
}

pub(crate) const USAGE: &str = "\
usage: fuxx [command]   (no command opens the app)

  ls                                   list sessions (#N* focused, #N+ on screen), then agent tabs
  new [--folder DIR] [--preset NAME] [--run CMD] [--name NAME]
      [--split right|down | --tab [--of TARGET]] [--background]
                                       open a session in a workspace of its own (--split: a pane
                                       beside TARGET's, --tab: a tab in it); prints its id
  new --ssh HOST [--tmux] [--name NAME] [--split right|down | --tab [--of TARGET]]
      [--background]                   open an SSH session (not with --folder, --preset or --run)
  close [TARGET]                       close a session
  focus [TARGET]                       show and focus a session
  rename [TARGET] NAME                 rename (\"\" restores the automatic name)
  send [TARGET] TEXT [--enter]         type text, optionally press Enter
  key [TARGET] KEY...                  press keys (enter, ctrl-c, up, f5, ...)
  paste [TARGET]                       paste standard input as one block
  read [TARGET] [--lines N] [--all]    print the screen text
  status [TARGET]                      print idle, working, waiting or done
  question [TARGET]                    print what a waiting session is asking
  answer [TARGET] TEXT [--force]       answer a waiting session (an agent tab: yes, always,
                                       or anything else to deny with it as the reason)
  wait [TARGET | --any] [--for waiting|done|idle|working|change|exit]
       [--text TEXT] [--timeout SECS]  block until the condition holds
       (at once if it already does; exit: the session closed). --text counts only
       text that appears after the wait starts, but a typed command is echoed too:
       use a marker it prints but doesn't contain, e.g. echo ALL''DONE or
       echo $((1+1))DONE (then wait for ALLDONE or 2DONE)
  events                               print one line per event until stopped
  note [TARGET] TEXT | --clear         a short line under the session's name
  progress [TARGET] 0-100 [--label TEXT] | --clear   a progress bar under the row
  notify [--title T] BODY              a macOS notification
  equalize [TARGET]                    even out the panes of a layout
  presets                              list agent presets
  browser open URL                     open the session's browser tab at URL (waits for the page)
  browser snapshot                     the page's outline; its controls get refs like e12
  browser click REF | fill REF TEXT | press KEY
                                       act on the page (refs from the latest snapshot)
  browser read | url                   the page's visible text | its address and title
  browser eval JS                      run JavaScript in the page; prints the result as JSON
  browser wait (--text T | --selector S) [--timeout SECS]
                                       until the page shows it (default 30 s, max 300)
  browser screenshot [PATH]            save a PNG of the page (default: a temp file); prints the path
  browser back | reload | close        go back, reload, or close the browser tab
       Every browser command takes --session TARGET (default: your session).
  link open URL                        open URL as a clicked link in your terminal or agent tab
                                       would (\"Open links in\"); returns at once. The open,
                                       xdg-open and $BROWSER shims fuxx puts in its terminals
                                       call it for a program's own browser opening
  ping                                 check that fuxx is reachable
  version                              print the version and the methods
  mcp                                  run as an MCP server on stdio
  daemon [run]                         run the session daemon in the foreground
  daemon status                        print whether the session daemon runs, and its details
  daemon stop [--force]                stop the session daemon (--force ends its sessions)
  help                                 this text

Every command but daemon takes --json. TARGET is s4, #2 or a session name.
status, question, answer and wait also take an agent tab: a2 (see ls).
Exit codes: 0 ok, 1 refused or nothing to show, 2 bad arguments, 3 fuxx not reachable, 124 wait timed out.
";

/// Command name → protocol method.
pub(crate) const COMMANDS: &[(&str, &str)] = &[
    ("ls", "session.list"),
    ("new", "session.new"),
    ("close", "session.close"),
    ("focus", "session.focus"),
    ("rename", "session.rename"),
    ("send", "session.send"),
    ("key", "session.key"),
    ("paste", "session.paste"),
    ("read", "session.read"),
    ("status", "session.status"),
    ("question", "session.question"),
    ("answer", "session.answer"),
    ("wait", "session.wait"),
    ("events", "events.subscribe"),
    ("note", "session.note"),
    ("progress", "session.progress"),
    ("notify", "notify"),
    ("equalize", "pane.equalize"),
    ("presets", "preset.list"),
    ("ping", "system.ping"),
    ("version", "system.version"),
];

/// `fuxx browser <word>` → (command, protocol method). The command (with its `browser `) is
/// what `render` and the flags go by.
const BROWSER_COMMANDS: &[(&str, &str)] = &[
    ("browser open", "browser.open"),
    ("browser snapshot", "browser.snapshot"),
    ("browser click", "browser.click"),
    ("browser fill", "browser.fill"),
    ("browser press", "browser.press"),
    ("browser read", "browser.read"),
    ("browser eval", "browser.eval"),
    ("browser wait", "browser.wait"),
    ("browser screenshot", "browser.screenshot"),
    ("browser url", "browser.url"),
    ("browser back", "browser.back"),
    ("browser reload", "browser.reload"),
    ("browser close", "browser.close"),
];

/// The flags a command accepts: (takes a value, switches).
fn flag_spec(cmd: &str) -> (&'static [&'static str], &'static [&'static str]) {
    match cmd {
        "browser wait" => (&["session", "text", "selector", "timeout"], &[]),
        browser if browser.starts_with("browser ") => (&["session"], &[]),
        "new" => (
            &["folder", "preset", "run", "name", "split", "of", "ssh"],
            &["background", "tmux", "tab"],
        ),
        "send" => (&[], &["enter"]),
        "read" => (&["lines"], &["all"]),
        "answer" => (&[], &["force"]),
        "wait" => (&["for", "text", "timeout"], &["any"]),
        "note" => (&[], &["clear"]),
        "progress" => (&["label"], &["clear"]),
        "notify" => (&["title"], &[]),
        _ => (&[], &[]),
    }
}

/// Arguments split into positionals, `--flag value` pairs and `--switch`es.
struct Args {
    pos: Vec<String>,
    vals: HashMap<String, String>,
    switches: HashSet<String>,
}

impl Args {
    fn split(cmd: &str, args: &[String]) -> Result<Args, String> {
        let (valued, switches) = flag_spec(cmd);
        let mut out = Args {
            pos: Vec::new(),
            vals: HashMap::new(),
            switches: HashSet::new(),
        };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if a == "--" {
                out.pos.extend(it.by_ref().cloned());
                break;
            }
            let Some(flag) = a.strip_prefix("--") else {
                out.pos.push(a.clone());
                continue;
            };
            let (name, inline) = match flag.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (flag, None),
            };
            if name == "json" || switches.contains(&name) {
                if inline.is_some() {
                    return Err(format!("--{name} takes no value"));
                }
                out.switches.insert(name.to_string());
            } else if valued.contains(&name) {
                let v = match inline {
                    Some(v) => v,
                    None => it
                        .next()
                        .cloned()
                        .ok_or_else(|| format!("--{name} needs a value"))?,
                };
                out.vals.insert(name.to_string(), v);
            } else {
                return Err(format!("unknown option --{name} for `fuxx {cmd}`"));
            }
        }
        Ok(out)
    }

    fn on(&self, name: &str) -> bool {
        self.switches.contains(name)
    }
    fn val(&self, name: &str) -> Option<&str> {
        self.vals.get(name).map(String::as_str)
    }
}

fn usage_err(cmd: &str, what: &str) -> String {
    format!("fuxx {cmd}: {what} (see `fuxx help`)")
}

/// `fuxx daemon [run | status | stop [--force]]`.
fn parse_daemon(args: &[String], json: bool) -> Result<DaemonCommand, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let cmd = match args[..] {
        _ if json => None,
        [] | ["run"] => Some(DaemonCommand::Run),
        ["status"] => Some(DaemonCommand::Status),
        ["stop"] => Some(DaemonCommand::Stop { force: false }),
        ["stop", "--force"] => Some(DaemonCommand::Stop { force: true }),
        _ => None,
    };
    cmd.ok_or_else(|| {
        "fuxx daemon: usage: fuxx daemon [run | status | stop [--force]] (see `fuxx help`)"
            .to_string()
    })
}

/// `--timeout SECS` → milliseconds.
fn timeout_ms(cmd: &str, secs: &str) -> Result<u64, String> {
    let secs: f64 = secs
        .parse()
        .ok()
        .filter(|s: &f64| s.is_finite() && *s >= 0.0)
        .ok_or_else(|| usage_err(cmd, "--timeout needs a number of seconds"))?;
    Ok((secs * 1000.0).round() as u64)
}

/// `fuxx browser <command> [ARGS] [--session TARGET] [--json]` (`args` after `browser`; a
/// `--json` given before `browser` is in it too).
fn parse_browser(args: &[String], caller: Option<u64>) -> Result<Cli, String> {
    let Some(word) = args.iter().position(|a| a != "--json") else {
        return Err(usage_err(
            "browser",
            "needs a command: open, snapshot, click, fill, press, read, eval, wait, \
             screenshot, url, back, reload or close",
        ));
    };
    let Some(&(cmd, method)) = BROWSER_COMMANDS
        .iter()
        .find(|(c, _)| c.strip_prefix("browser ") == Some(args[word].as_str()))
    else {
        return Err(format!(
            "fuxx browser: unknown command: {} (see `fuxx help`)",
            args[word]
        ));
    };
    let mut tail = args[..word].to_vec();
    tail.extend_from_slice(&args[word + 1..]);
    let a = Args::split(cmd, &tail)?;
    let pos = &a.pos;
    let mut params = Map::new();
    // The positionals `names` stand for, in order: exactly that many.
    let mut take = |names: &[&str], keys: &[&str]| -> Result<(), String> {
        if pos.len() != names.len() {
            return Err(usage_err(
                cmd,
                &if names.is_empty() {
                    "takes no arguments".to_string()
                } else {
                    format!("expects {}", names.join(" "))
                },
            ));
        }
        for (key, value) in keys.iter().zip(pos) {
            params.insert(key.to_string(), json!(value));
        }
        Ok(())
    };
    match cmd {
        "browser open" => take(&["URL"], &["url"])?,
        "browser click" => take(&["REF"], &["ref"])?,
        "browser fill" => take(&["REF", "TEXT"], &["ref", "text"])?,
        "browser press" => take(&["KEY"], &["key"])?,
        "browser eval" => take(&["JS"], &["js"])?,
        "browser screenshot" if pos.len() <= 1 => take(&vec!["PATH"; pos.len()], &["path"])?,
        "browser screenshot" => return Err(usage_err(cmd, "expects at most a PATH")),
        "browser wait" => {
            take(&[], &[])?;
            if a.val("text").is_none() && a.val("selector").is_none() {
                return Err(usage_err(cmd, "needs --text or --selector"));
            }
            for key in ["text", "selector"] {
                if let Some(v) = a.val(key) {
                    params.insert(key.into(), json!(v));
                }
            }
            if let Some(t) = a.val("timeout") {
                params.insert("timeout_ms".into(), json!(timeout_ms(cmd, t)?));
            }
        }
        _ => take(&[], &[])?,
    }
    if let Some(target) = a.val("session") {
        params.insert("target".into(), json!(target));
    }
    if let Some(c) = caller {
        params.insert("caller".into(), json!(c));
    }
    Ok(Cli::Call {
        command: cmd,
        request: Request {
            id: None,
            method: method.to_string(),
            params: Value::Object(params),
        },
        json: a.on("json"),
        stream: false,
    })
}

/// `fuxx link open URL [--json]` (`args` after `link`; a `--json` given before `link` is in it
/// too): the URL as a clicked link in the calling terminal (`caller`) or agent tab
/// (`with_agent`) would open. Answered at once, never after the page loads.
fn parse_link(args: &[String], caller: Option<u64>) -> Result<Cli, String> {
    let cmd = "link open";
    let Some(word) = args.iter().position(|a| a != "--json") else {
        return Err(usage_err("link", "needs a command: open"));
    };
    if args[word] != "open" {
        return Err(format!(
            "fuxx link: unknown command: {} (see `fuxx help`)",
            args[word]
        ));
    }
    let mut tail = args[..word].to_vec();
    tail.extend_from_slice(&args[word + 1..]);
    let a = Args::split(cmd, &tail).map_err(|e| format!("fuxx {cmd}: {e}"))?;
    let [url] = a.pos.as_slice() else {
        return Err(usage_err(cmd, "expects URL"));
    };
    // Chore 35: an absolute path to a page (the shims' `open page.html`, made absolute) goes as
    // its `file://` address, its `..` and links resolved when it is there.
    let path = std::path::Path::new(url);
    let page = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let url = crate::browser_url::page_url(&page)
        .filter(|_| path.is_absolute())
        .unwrap_or_else(|| url.clone());
    let mut params = Map::new();
    params.insert("url".into(), json!(url));
    if let Some(c) = caller {
        params.insert("caller".into(), json!(c));
    }
    Ok(Cli::Call {
        command: cmd,
        request: Request {
            id: None,
            method: "link.open".to_string(),
            params: Value::Object(params),
        },
        json: a.on("json"),
        stream: false,
    })
}

/// `fuxx link open` run by an agent tab's process: the tab (`agent`, `FUXX_AGENT_TAB`'s `aN`)
/// as the request's `agent`, unless a terminal (`caller`) already asks or it is empty. Any other
/// command is as it was.
pub fn with_agent(cli: Cli, agent: Option<&str>) -> Cli {
    match cli {
        Cli::Call {
            command: "link open",
            mut request,
            json,
            stream,
        } => {
            if let Some(agent) = agent.filter(|a| !a.is_empty())
                && request.params.get("caller").is_none()
            {
                request.params["agent"] = json!(agent);
            }
            Cli::Call {
                command: "link open",
                request,
                json,
                stream,
            }
        }
        other => other,
    }
}

/// Parse the command line (without argv[0]). `caller` is the session in `FUXX_SESSION`.
/// Only no arguments (or macOS's `-psn_…` launch argument) opens the app; anything else that
/// isn't a command is an error, so a typo never opens a window.
pub fn parse(args: &[String], caller: Option<u64>) -> Result<Cli, String> {
    // `--json` may also come before the command: it's moved to just after the command word.
    let leading_json = args.iter().take_while(|a| *a == "--json").count();
    let rest = &args[leading_json..];
    let Some(first) = rest.first() else {
        return if leading_json > 0 {
            Err("fuxx: --json needs a command (see `fuxx help`)".to_string())
        } else {
            Ok(Cli::Gui)
        };
    };
    if leading_json == 0 && first.starts_with("-psn_") {
        return Ok(Cli::Gui);
    }
    match first.as_str() {
        "help" | "--help" | "-h" => return Ok(Cli::Help(USAGE.to_string())),
        "mcp" => return Ok(Cli::Mcp),
        "daemon" => return parse_daemon(&rest[1..], leading_json > 0).map(Cli::Daemon),
        "browser" => return parse_browser(&[&args[..leading_json], &rest[1..]].concat(), caller),
        "link" => return parse_link(&[&args[..leading_json], &rest[1..]].concat(), caller),
        // M10c self-test: hidden, not in USAGE.
        "__browser-probe" => {
            return if leading_json == 0 && rest.len() == 1 {
                Ok(Cli::BrowserProbe)
            } else {
                Err("fuxx: usage: fuxx __browser-probe".to_string())
            };
        }
        // M11b spike: hidden, not in USAGE.
        "__pane-browser-probe" => {
            return if leading_json == 0 && rest.len() == 1 {
                Ok(Cli::PaneBrowserProbe)
            } else {
                Err("fuxx: usage: fuxx __pane-browser-probe".to_string())
            };
        }
        _ => {}
    }
    let Some(&(cmd, method)) = COMMANDS.iter().find(|(c, _)| *c == first.as_str()) else {
        return Err(format!("fuxx: unknown command: {first} (see `fuxx help`)"));
    };
    let mut tail: Vec<String> = Vec::with_capacity(rest.len());
    if leading_json > 0 {
        tail.push("--json".to_string());
    }
    tail.extend_from_slice(&rest[1..]);
    let a = Args::split(cmd, &tail)?;
    let mut params = Map::new();
    let pos = &a.pos;
    let n = pos.len();

    // `[TARGET] X`: how many positionals the command needs besides the optional target.
    let target_then =
        |want: usize, params: &mut Map<String, Value>| -> Result<Vec<String>, String> {
            if n == want {
                Ok(pos.clone())
            } else if n == want + 1 {
                params.insert("target".into(), json!(pos[0]));
                Ok(pos[1..].to_vec())
            } else {
                Err(usage_err(cmd, "wrong number of arguments"))
            }
        };

    match cmd {
        "ls" | "presets" | "ping" | "version" | "events" => {
            if n != 0 {
                return Err(usage_err(cmd, "takes no arguments"));
            }
        }
        "close" | "focus" | "status" | "question" | "equalize" | "paste" => {
            target_then(0, &mut params)?;
            if cmd == "paste" {
                params.insert("text".into(), Value::Null);
            }
        }
        "new" => {
            if n != 0 {
                return Err(usage_err(cmd, "takes no arguments"));
            }
            let split = a.val("split");
            if let Some(s) = split
                && s != "right"
                && s != "down"
            {
                return Err(usage_err(cmd, "--split must be right or down"));
            }
            if split.is_some() && a.on("tab") {
                return Err(usage_err(cmd, "--split and --tab can't be combined"));
            }
            if a.val("of").is_some() && split.is_none() && !a.on("tab") {
                return Err(usage_err(cmd, "--of needs --split or --tab"));
            }
            if let Some(host) = a.val("ssh") {
                if let Some(clash) = ["folder", "preset", "run"]
                    .into_iter()
                    .find(|k| a.val(k).is_some())
                {
                    return Err(usage_err(
                        cmd,
                        &format!("--ssh and --{clash} can't be combined"),
                    ));
                }
                params.insert("ssh".into(), json!({ "host": host, "tmux": a.on("tmux") }));
            } else if a.on("tmux") {
                return Err(usage_err(cmd, "--tmux needs --ssh"));
            }
            for k in ["folder", "preset", "run", "name", "split", "of"] {
                params.insert(k.into(), a.val(k).map_or(Value::Null, |v| json!(v)));
            }
            params.insert("tab".into(), json!(a.on("tab")));
            params.insert("background".into(), json!(a.on("background")));
        }
        "rename" => {
            let rest = target_then(1, &mut params)?;
            params.insert("name".into(), json!(rest[0]));
        }
        "send" => {
            let rest = target_then(1, &mut params)?;
            params.insert("text".into(), json!(rest[0]));
            params.insert("enter".into(), json!(a.on("enter")));
        }
        "answer" => {
            let rest = target_then(1, &mut params)?;
            params.insert("text".into(), json!(rest[0]));
            params.insert("force".into(), json!(a.on("force")));
        }
        "key" => {
            if n == 0 {
                return Err(usage_err(cmd, "needs at least one key"));
            }
            let keys = if n >= 2 && key_bytes(&pos[0], false).is_none() {
                params.insert("target".into(), json!(pos[0]));
                &pos[1..]
            } else {
                &pos[..]
            };
            params.insert("keys".into(), json!(keys));
        }
        "read" => {
            target_then(0, &mut params)?;
            if let Some(l) = a.val("lines") {
                let l: u64 = l
                    .parse()
                    .map_err(|_| usage_err(cmd, "--lines needs a whole number"))?;
                params.insert("lines".into(), json!(l));
            }
            params.insert("all".into(), json!(a.on("all")));
        }
        "wait" => {
            if a.on("any") {
                if n != 0 {
                    return Err(usage_err(cmd, "--any takes no target"));
                }
            } else {
                target_then(0, &mut params)?;
            }
            params.insert("any".into(), json!(a.on("any")));
            for (flag, key) in [("for", "for"), ("text", "text")] {
                if let Some(v) = a.val(flag) {
                    params.insert(key.into(), json!(v));
                }
            }
            if let Some(t) = a.val("timeout") {
                params.insert("timeout_ms".into(), json!(timeout_ms(cmd, t)?));
            }
        }
        "note" => {
            if a.on("clear") {
                target_then(0, &mut params)?;
                params.insert("text".into(), Value::Null);
            } else {
                let rest = target_then(1, &mut params)?;
                params.insert("text".into(), json!(rest[0]));
            }
        }
        "progress" => {
            if a.on("clear") {
                target_then(0, &mut params)?;
                params.insert("percent".into(), Value::Null);
            } else {
                let rest = target_then(1, &mut params)?;
                let pct: u64 = rest[0]
                    .parse()
                    .ok()
                    .filter(|p| *p <= 100)
                    .ok_or_else(|| usage_err(cmd, "percent must be 0 to 100"))?;
                params.insert("percent".into(), json!(pct));
            }
            if let Some(l) = a.val("label") {
                params.insert("label".into(), json!(l));
            }
        }
        "notify" => {
            if n != 1 {
                return Err(usage_err(cmd, "needs a body"));
            }
            if let Some(t) = a.val("title") {
                params.insert("title".into(), json!(t));
            }
            params.insert("body".into(), json!(pos[0]));
        }
        _ => unreachable!("every command in COMMANDS is handled"),
    }

    if let Some(c) = caller {
        params.insert("caller".into(), json!(c));
    }
    Ok(Cli::Call {
        command: cmd,
        request: Request {
            id: None,
            method: method.to_string(),
            params: Value::Object(params),
        },
        json: a.on("json"),
        stream: matches!(cmd, "events" | "wait"),
    })
}

/// A session id as `s4`, from a number or an already-formatted string.
fn id_text(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => Some(format!("s{n}")),
        Value::String(s) => Some(s.clone()),
        Value::Object(o) => o.get("id").and_then(id_text),
        _ => None,
    }
}

fn str_of<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// `/Users/me/w/api` → `~/w/api`, given the home folder.
fn tildify(path: &str, home: &str) -> String {
    if home.is_empty() {
        return path.to_string();
    }
    match path.strip_prefix(home) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("~{rest}"),
        _ => path.to_string(),
    }
}

/// One `ls` row: `*` marks the focused session and `+` another one on screen (like `git branch`),
/// then id, number, status, name, folder, preset, and progress and note when set.
fn session_line(s: &Value) -> String {
    let flag = |key: &str| s.get(key).and_then(Value::as_bool).unwrap_or(false);
    // The id stays the first word, so `awk '{print $1}'` gets it; the marker follows the number.
    let marker = match (flag("focused"), flag("on_screen")) {
        (true, _) => "*",
        (false, true) => "+",
        _ => "",
    };
    let mut line = id_text(&s["id"]).unwrap_or_else(|| "?".into());
    if let Some(n) = s.get("number").and_then(Value::as_u64) {
        line.push_str(&format!("  #{n}{marker}"));
    }
    // A session lost with the background service says so instead of its frozen status.
    let lost = s.get("live").and_then(Value::as_bool) == Some(false);
    let status = if lost {
        Some("lost")
    } else {
        str_of(s, "status")
    };
    for v in [status, str_of(s, "name")].into_iter().flatten() {
        line.push_str(&format!("  {v}"));
    }
    if let Some(host) = str_of(s, "ssh") {
        line.push_str(&format!("  [ssh:{host}]"));
    }
    if let Some(f) = str_of(s, "project") {
        let home = std::env::var("HOME").unwrap_or_default();
        line.push_str(&format!("  [{}]", tildify(f, &home)));
    }
    if let Some(p) = str_of(s, "preset") {
        line.push_str(&format!("  ({p})"));
    }
    // As the sidebar shows them: `40% tests · building`.
    let progress =
        s["progress"]["percent"]
            .as_u64()
            .map(|percent| match str_of(&s["progress"], "label") {
                Some(label) => format!("{percent}% {label}"),
                None => format!("{percent}%"),
            });
    let extra: Vec<String> = progress
        .into_iter()
        .chain(str_of(s, "note").map(str::to_string))
        .collect();
    if !extra.is_empty() {
        line.push_str(&format!("  {}", extra.join(" · ")));
    }
    line
}

/// `HH:MM:SS` from unix milliseconds, shifted by a UTC offset in seconds.
fn clock_hms(ms: u64, utc_offset_secs: i64) -> String {
    let secs = (ms as i64 / 1000 + utc_offset_secs).rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// macOS `struct tm` (<time.h>).
#[repr(C)]
struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: std::ffi::c_long,
    tm_zone: *const std::ffi::c_char,
}

unsafe extern "C" {
    fn localtime_r(time: *const i64, out: *mut Tm) -> *mut Tm;
}

/// The machine's UTC offset at that moment (seconds east), 0 if it can't be read.
pub(crate) fn local_utc_offset(ms: u64) -> i64 {
    let t = (ms / 1000) as i64;
    let mut tm = std::mem::MaybeUninit::<Tm>::zeroed();
    // SAFETY: `t` and `tm` are valid for the call; localtime_r fills `tm` and returns it
    // (or null on failure, in which case we don't read it).
    unsafe {
        if localtime_r(&t, tm.as_mut_ptr()).is_null() {
            return 0;
        }
        tm.assume_init().tm_gmtoff as i64
    }
}

/// `HH:MM:SS` in local time.
fn clock(ms: u64) -> String {
    clock_hms(ms, local_utc_offset(ms))
}

fn event_line(e: &Value) -> String {
    let mut line = clock(e["ts"].as_u64().unwrap_or(0));
    if let Some(s) = e.get("session").filter(|s| s.is_object()) {
        line.push_str("  ");
        line.push_str(&id_text(&s["id"]).unwrap_or_else(|| "?".into()));
        if let Some(n) = s.get("number").and_then(Value::as_u64) {
            line.push_str(&format!(" #{n}"));
        }
        if let Some(name) = str_of(s, "name") {
            line.push_str(&format!(" {name}"));
        }
    }
    match (str_of(e, "from"), str_of(e, "to")) {
        (Some(from), Some(to)) => line.push_str(&format!("  {from} → {to}")),
        _ => {
            if let Some(kind) = str_of(e, "event") {
                line.push_str(&format!("  {kind}"));
            }
            // A notification shows its text as `title: body`.
            let extra = match (str_of(e, "title"), str_of(e, "body")) {
                (Some(title), Some(body)) => Some(format!("{title}: {body}")),
                (title, body) => title.or(body).map(str::to_string),
            };
            if let Some(extra) = extra {
                line.push_str(&format!(" {extra}"));
            }
        }
    }
    line
}

/// `text` without terminal control sequences, for printing page-derived text: every control
/// character goes (C0 including ESC, DEL, and C1 such as U+009B) except `\n` and `\t`, so a page
/// can't retitle a session, raise a notification or clear the screen through what we print.
pub fn plain_text(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

/// A browser's page as `url: …` and `title: …` lines (no title line while it has none), and a
/// last `loading` line while it is still loading.
fn page_lines(page: &Value) -> String {
    let mut lines = vec![format!(
        "url: {}",
        plain_text(page["url"].as_str().unwrap_or_default())
    )];
    if let Some(title) = str_of(page, "title") {
        lines.push(format!("title: {}", plain_text(title)));
    }
    if page["loading"].as_bool() == Some(true) {
        lines.push("loading".to_string());
    }
    lines.join("\n")
}

/// What to print for a successful reply (no trailing newline; empty means print nothing).
pub fn render(command: &str, result: &Value, json: bool) -> String {
    if json {
        return result.to_string();
    }
    match command {
        "browser open" | "browser back" | "browser reload" | "browser url" => page_lines(result),
        "browser snapshot" => match serde_json::from_value(result.clone()) {
            Ok(snapshot) => plain_text(&render_outline(&snapshot)),
            Err(_) => result.to_string(),
        },
        "browser read" => plain_text(str_of(result, "text").unwrap_or_default()),
        "browser eval" => plain_text(
            &serde_json::to_string_pretty(&result["value"])
                .expect("a JSON value always serializes"),
        ),
        "browser screenshot" => str_of(result, "path").unwrap_or_default().to_string(),
        "ls" => {
            let list = result.get("sessions").unwrap_or(result);
            list.as_array()
                .map(|a| a.iter().map(session_line).collect::<Vec<_>>().join("\n"))
                .unwrap_or_default()
        }
        "new" | "wait" => id_text(result).unwrap_or_default(),
        "read" | "question" | "status" => match result {
            Value::String(s) => s.clone(),
            Value::Object(_) => str_of(result, "text")
                .or_else(|| str_of(result, "status"))
                .unwrap_or_default()
                .to_string(),
            _ => String::new(),
        },
        "events" => event_line(result),
        "ping" => "pong".to_string(),
        "presets" => result
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| p.as_str().or_else(|| str_of(p, "name")))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default(),
        "version" => match result {
            Value::String(s) => s.clone(),
            _ => {
                let v = str_of(result, "version").unwrap_or("?");
                let methods: Vec<&str> = result["methods"]
                    .as_array()
                    .map(|m| m.iter().filter_map(Value::as_str).collect())
                    .unwrap_or_default();
                if methods.is_empty() {
                    v.to_string()
                } else {
                    format!("{v}\n{}", methods.join("\n"))
                }
            }
        },
        _ => String::new(),
    }
}

/// The process exit code for an error reply's `code`.
pub fn exit_code(error_code: &str) -> i32 {
    match error_code {
        "timeout" => 124,
        "bad_request" | "unknown_method" => 2,
        "unavailable" => 3,
        _ => 1,
    }
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
