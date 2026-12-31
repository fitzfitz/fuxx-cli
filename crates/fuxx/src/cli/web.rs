//! `fuxx browser <word>`: its arguments as a `browser.*` request.
//! Must not: check what the app checks (`fuxx_browser::command`), or word an answer (`fuxx_browser::answer`).

use serde_json::{Map, Value, json};

use fuxx_wire::scripting::Request;

use super::{Args, Cli, timeout_ms, usage_err};

/// `fuxx browser <word>` → (command, protocol method). The command (with its `browser `) is
/// what `render` and the flags go by.
pub(super) const COMMANDS: &[(&str, &str)] = &[
    ("browser open", "browser.open"),
    ("browser snapshot", "browser.snapshot"),
    ("browser click", "browser.click"),
    ("browser fill", "browser.fill"),
    ("browser press", "browser.press"),
    ("browser hover", "browser.hover"),
    ("browser scroll", "browser.scroll"),
    ("browser select", "browser.select"),
    ("browser check", "browser.check"),
    ("browser uncheck", "browser.uncheck"),
    ("browser upload", "browser.upload"),
    ("browser drag", "browser.drag"),
    ("browser dialog", "browser.dialog"),
    ("browser find", "browser.find"),
    ("browser highlight", "browser.highlight"),
    ("browser console", "browser.console"),
    ("browser network", "browser.network"),
    ("browser device", "browser.device"),
    ("browser cdp", "browser.cdp"),
    ("browser read", "browser.read"),
    ("browser eval", "browser.eval"),
    ("browser wait", "browser.wait"),
    ("browser screenshot", "browser.screenshot"),
    ("browser url", "browser.url"),
    ("browser back", "browser.back"),
    ("browser reload", "browser.reload"),
    ("browser close", "browser.close"),
    ("browser tabs", "browser.tabs"),
    ("browser tab", "browser.tab"),
    ("browser new-tab", "browser.new_tab"),
    ("browser comments", "browser.comments"),
];

/// The protocol method of a browser command.
pub(super) fn method(command: &str) -> Option<&'static str> {
    COMMANDS
        .iter()
        .find(|(c, _)| *c == command)
        .map(|(_, m)| *m)
}

/// The flags of a browser command; each takes a value.
pub(super) fn flags(cmd: &str) -> &'static [&'static str] {
    match cmd {
        "browser wait" => &["session", "text", "selector", "timeout"],
        "browser comments" => &["session", "resolve"],
        "browser find" => &["session", "role", "name", "text", "label", "testid"],
        "browser scroll" => &["session", "expect-url", "why", "by"],
        "browser highlight" => &["session", "why"],
        "browser click" | "browser fill" | "browser press" | "browser hover" | "browser select"
        | "browser check" | "browser uncheck" | "browser upload" | "browser drag"
        | "browser dialog" | "browser eval" | "browser back" | "browser reload"
        | "browser close" | "browser device" => &["session", "expect-url", "why"],
        _ => &["session"],
    }
}

/// `fuxx browser <command> [ARGS] [--session TARGET] [--json]` (`args` after `browser`; a
/// `--json` given before `browser` is in it too).
pub(super) fn parse(args: &[String], caller: Option<u64>) -> Result<Cli, String> {
    let Some(word) = args.iter().position(|a| a != "--json") else {
        let words: Vec<&str> = (COMMANDS.iter())
            .filter_map(|(c, _)| c.strip_prefix("browser "))
            .collect();
        let what = format!("needs a command: {}", words.join(", "));
        return Err(usage_err("browser", &what));
    };
    let Some(&(cmd, method)) = COMMANDS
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
    let mut params = positionals(cmd, &a.pos)?;
    // Flags that go along as they are.
    for (flag, key) in [
        ("session", "target"),
        ("expect-url", "expect_url"),
        ("why", "why"),
        ("text", "text"),
        ("selector", "selector"),
        ("role", "role"),
        ("name", "name"),
        ("label", "label"),
        ("testid", "testid"),
    ] {
        if let Some(value) = a.val(flag) {
            params.insert(key.into(), json!(value));
        }
    }
    let mut insert = |key: &str, value: Value| params.insert(key.into(), value);
    if let Some(pages) = a.val("by") {
        let pages: f64 = (pages.parse().ok())
            .filter(|n: &f64| n.is_finite())
            .ok_or_else(|| usage_err(cmd, "--by needs a number of pages"))?;
        insert("pages", json!(pages));
    }
    if let Some(t) = a.val("timeout") {
        insert("timeout_ms", json!(timeout_ms(cmd, t)?));
    }
    if let Some(n) = a.val("resolve") {
        let number: u32 =
            (n.parse()).map_err(|_| usage_err(cmd, "--resolve needs a comment's number"))?;
        insert("resolve", json!(number));
    }
    if let Some(c) = caller {
        insert("caller", json!(c));
    }
    let given = |flags: &[&str]| flags.iter().filter(|f| a.val(f).is_some()).count();
    if cmd == "browser wait" && given(&["text", "selector"]) == 0 {
        return Err(usage_err(cmd, "needs --text or --selector"));
    }
    if cmd == "browser find" && given(&["role", "text", "label", "testid"]) != 1 {
        let what = "needs one of --role, --text, --label and --testid";
        return Err(usage_err(cmd, what));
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

/// What a command takes without a flag: its names in the usage, their keys, and how many may be left out.
fn takes(cmd: &str) -> (&'static [&'static str], &'static [&'static str], usize) {
    match cmd {
        "browser open" => (&["URL"], &["url"], 0),
        "browser click" | "browser hover" | "browser check" | "browser uncheck"
        | "browser highlight" => (&["REF"], &["ref"], 0),
        "browser fill" | "browser select" => (&["REF", "TEXT"], &["ref", "text"], 0),
        "browser press" => (&["KEY"], &["key"], 0),
        "browser scroll" => (&["REF"], &["ref"], 1),
        "browser dialog" => (&["accept|dismiss", "TEXT"], &["accept", "text"], 1),
        "browser upload" => (&["REF", "PATH"], &["ref", "path"], 0),
        "browser drag" => (&["REF", "TO"], &["ref", "to"], 0),
        "browser eval" => (&["JS"], &["js"], 0),
        "browser screenshot" => (&["PATH"], &["path"], 1),
        "browser tab" => (&["N"], &["n"], 0),
        "browser network" => (&["N"], &["n"], 1),
        "browser device" => (&["phone|tablet|WxH|off"], &["size"], 0),
        "browser new-tab" => (&["URL"], &["url"], 1),
        _ => (&[], &[], 0),
    }
}

/// `pos` under the keys of `takes`.
fn positionals(cmd: &str, pos: &[String]) -> Result<Map<String, Value>, String> {
    let (names, keys, optional) = takes(cmd);
    if pos.len() > names.len() || pos.len() + optional < names.len() {
        return Err(usage_err(
            cmd,
            &match (names, optional) {
                ([], _) => "takes no arguments".to_string(),
                (_, 0) => format!("expects {}", names.join(" ")),
                _ if names.len() > 1 => format!("expects {}, and maybe {}", names[0], names[1]),
                _ => format!("expects at most a {}", names.join(" ")),
            },
        ));
    }
    let mut params = Map::new();
    for (key, value) in keys.iter().zip(pos) {
        let value = match *key {
            "n" => {
                let what = match cmd {
                    "browser network" => "expects N, a request's number (see network)",
                    _ => "expects N, a tab's number (see tabs)",
                };
                json!(value.parse::<u32>().map_err(|_| usage_err(cmd, what))?)
            }
            "accept" => match value.as_str() {
                "accept" => json!(true),
                "dismiss" => json!(false),
                _ => return Err(usage_err(cmd, "expects accept or dismiss")),
            },
            _ => json!(value),
        };
        params.insert(key.to_string(), value);
    }
    Ok(params)
}

#[cfg(test)]
#[path = "web_tests.rs"]
mod tests;
