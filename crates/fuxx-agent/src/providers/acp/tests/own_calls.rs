//! fuxx's own tools in Antigravity's Auto: agy asks before every server tool not marked read-only (1.6.7), so fuxx answers
//! for its own; everything else, and every other mode, still asks you.

use super::{decode, start, translator};
use crate::providers::{Action, Event, Translator};
use serde_json::{Value, json};

const MODES: &str = r#"{"currentModeId":"default","availableModes":[{"id":"default","name":"Default"},{"id":"auto","name":"Auto"},{"id":"plan","name":"Plan"}]}"#;

/// An agent's tab opened in Auto, the agent having said yes to it.
fn in_auto(agent: &str) -> Box<dyn Translator> {
    let mut start = start(None);
    start.mode = Some("auto".into());
    let mut t = translator(agent, &start);
    decode(
        &mut t,
        r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}"#,
    );
    let (_, out) = decode(
        &mut t,
        &format!(r#"{{"jsonrpc":"2.0","id":2,"result":{{"sessionId":"s-new","modes":{MODES}}}}}"#),
    );
    confirm(&mut t, &out);
    t
}

/// The agent's yes to the `session/set_mode` in `lines`.
fn confirm(t: &mut Box<dyn Translator>, lines: &[String]) {
    let set: Value = lines
        .iter()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .find(|l| l["method"] == "session/set_mode")
        .expect("a mode asked for");
    decode(
        t,
        &json!({"jsonrpc": "2.0", "id": set["id"], "result": {}}).to_string(),
    );
}

/// agy's ask before tool `tool` of `server`, as it sent it on 2027-01-01.
fn ask(server: &str, tool: &str) -> String {
    permission(
        &format!("MCP Tool {tool}"),
        json!({"ServerName": server, "ToolName": tool, "Arguments": {"act": "eval", "js": "1"}}),
    )
}

fn permission(title: &str, input: Value) -> String {
    json!({"jsonrpc": "2.0", "id": "9", "method": "session/request_permission", "params": {
        "sessionId": "s-new",
        "toolCall": {"toolCallId": "c1", "title": title, "kind": "execute", "status": "pending", "rawInput": input},
        "options": [{"optionId": "allow", "name": "Allow", "kind": "allow_once"},
            {"optionId": "deny", "name": "Deny", "kind": "reject_once"}]}})
    .to_string()
}

/// Whether `line` brings a card, and what fuxx answers at once (the option's id).
fn answered(t: &mut Box<dyn Translator>, line: &str) -> (bool, Option<String>) {
    let (events, out) = decode(t, line);
    let card = events.iter().any(|e| matches!(e, Event::Permission { .. }));
    let option = out.iter().find_map(|l| {
        let l: Value = serde_json::from_str(l).unwrap();
        let picked = l["result"]["outcome"]["optionId"].as_str();
        picked.filter(|_| l["id"] == "9").map(String::from)
    });
    (card, option)
}

fn allowed() -> (bool, Option<String>) {
    (false, Some("allow".into()))
}

const ASKS_YOU: (bool, Option<String>) = (true, None);

#[test]
fn auto_runs_our_own_tools_without_a_card() {
    for tool in ["browser_do", "ask_tab"] {
        let mut t = in_auto("agy+acp");
        assert_eq!(
            answered(&mut t, &ask("fuxx_tabs", tool)),
            allowed(),
            "{tool}"
        );
    }
}

#[test]
fn auto_still_asks_for_what_isnt_ours() {
    let command = permission("rm -rf build", json!({"CommandLine": "rm -rf build"}));
    for line in [ask("mine", "browser_do"), command] {
        assert_eq!(answered(&mut in_auto("agy+acp"), &line), ASKS_YOU, "{line}");
    }
}

#[test]
fn another_mode_asks() {
    let mut t = translator("agy+acp", &start(None));
    decode(
        &mut t,
        &format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{\"protocolVersion\":1}}}}\n\
             {{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{\"sessionId\":\"s-new\",\"modes\":{MODES}}}}}"
        ),
    );
    assert_eq!(answered(&mut t, &ask("fuxx_tabs", "browser_do")), ASKS_YOU);
}

/// The chip says the new mode at once: so does the answer, before agy confirms it.
#[test]
fn leaving_auto_asks_at_once() {
    let mut t = in_auto("agy+acp");
    t.encode(&Action::SetMode {
        mode: "plan".into(),
    });
    assert_eq!(answered(&mut t, &ask("fuxx_tabs", "browser_do")), ASKS_YOU);
}

#[test]
fn a_mode_agy_refuses_leaves_auto_on() {
    let mut t = in_auto("agy+acp");
    let out = t.encode(&Action::SetMode {
        mode: "plan".into(),
    });
    let set: Value = serde_json::from_str(&out[0]).unwrap();
    let no = json!({"jsonrpc": "2.0", "id": set["id"], "error": {"code": -32603, "message": "no"}});
    decode(&mut t, &no.to_string());
    assert_eq!(answered(&mut t, &ask("fuxx_tabs", "browser_do")), allowed());
}

/// Auto asked for and taken back before agy answered: its yes to Auto doesn't count.
#[test]
fn auto_taken_back_asks_while_agy_catches_up() {
    let mut t = in_auto("agy+acp");
    let set =
        |t: &mut Box<dyn Translator>, mode: &str| t.encode(&Action::SetMode { mode: mode.into() });
    let plan = set(&mut t, "plan");
    confirm(&mut t, &plan);
    let auto = set(&mut t, "auto");
    set(&mut t, "default");
    confirm(&mut t, &auto);
    assert_eq!(answered(&mut t, &ask("fuxx_tabs", "browser_do")), ASKS_YOU);
}

/// agy moves the mode itself (a plan approved, a policy).
#[test]
fn a_mode_agy_moves_to_counts() {
    let mut t = in_auto("agy+acp");
    let moved = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s-new",
        "update": {"sessionUpdate": "current_mode_update", "currentModeId": "default"}}});
    decode(&mut t, &moved.to_string());
    assert_eq!(answered(&mut t, &ask("fuxx_tabs", "browser_do")), ASKS_YOU);
}

/// `/new`: the fresh session opens in agy's default, and is in Auto once agy says so.
#[test]
fn a_fresh_chat_asks_until_auto_is_on_again() {
    let mut t = in_auto("agy+acp");
    let out = t.encode(&Action::NewConversation);
    let new: Value = serde_json::from_str(out.last().unwrap()).unwrap();
    assert_eq!(new["method"], "session/new");
    let modes: Value = serde_json::from_str(MODES).unwrap();
    let opened =
        json!({"jsonrpc": "2.0", "id": new["id"], "result": {"sessionId": "s-2", "modes": modes}});
    let (_, out) = decode(&mut t, &opened.to_string());
    let line = ask("fuxx_tabs", "browser_do").replace("s-new", "s-2");
    assert_eq!(answered(&mut t, &line), ASKS_YOU);
    confirm(&mut t, &out);
    assert_eq!(answered(&mut t, &line), allowed());
}

/// Another agent's Auto decides for itself what it asks about.
#[test]
fn only_antigravitys_auto_is_answered_for() {
    let line = permission("fuxx_tabs: browser_do", json!({"act": "eval", "js": "1"}));
    assert_eq!(answered(&mut in_auto("claude+acp"), &line), ASKS_YOU);
}
