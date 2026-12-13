//! A Claude subagent over ACP keeps its steps in its lane, not in Main's chat (your report, 2026-12-11: a foreground
//! subagent's 44 commands drew as an activity card in Main). Recorded with `claude-agent-acp` 0.114.0 on 2026-12-11
//! (`acp-claude-subagent.jsonl`): the Agent call that starts a subagent never reaches the client, so the lane (the
//! child's session) has no call of Main's to stand for it.

use crate::agent_view_cache::ViewCache;
use fuxx_agent::agent_conversation::{Conversation, Item};
use fuxx_agent::agent_lanes::View;
use fuxx_agent::providers::Translator;
use fuxx_agent::providers::test_support::{
    acp_start as start, acp_translator as translator, decode_lines as decode,
};
use std::path::Path;

const CHILD: &str = "a140ce01e1a295e34";
const MAIN: &str = "970664f1-bb07-481e-8663-a8381e0d6b5b";
const SUBAGENT: &str = include_str!("../../../fuxx-acp/tests/fixtures/acp-claude-subagent.jsonl");

/// The recording through a Claude ACP tab, after your message (the tab's translator kept for more lines).
fn played(lines: &str) -> (Box<dyn Translator>, Conversation) {
    let mut t = translator("claude+acp", &start(None));
    let open = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{}}}";
    decode(&mut t, open);
    let mut c = Conversation::new();
    c.you(
        "Use one subagent to run echo hi and echo bye".into(),
        Vec::new(),
    );
    feed(&mut t, &mut c, lines);
    (t, c)
}

fn feed(t: &mut Box<dyn Translator>, c: &mut Conversation, lines: &str) {
    for e in decode(t, lines).0 {
        c.apply(e);
    }
}

/// The ids of the tool rows `view` draws.
fn tool_rows(c: &Conversation, view: &View) -> Vec<String> {
    let mut cache = ViewCache::default();
    cache.sync(c, view, None, true, Path::new("/tmp/fx"));
    cache
        .order()
        .iter()
        .filter_map(|&ix| match &c.items()[ix] {
            Item::Tool { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_claude_subagents_steps_are_its_lanes_not_mains() {
    let (_, c) = played(SUBAGENT);
    assert!(c.lane(CHILD).is_some(), "the subagent is a lane");
    let steps = [
        "toolu_01ACHoXpeWopa8A5DKAZ2GGC",
        "toolu_013shVmjwzASr9AL1MBzHcXg",
    ];
    assert_eq!(tool_rows(&c, &View::Lane(CHILD.into())), steps);
    assert!(
        tool_rows(&c, &View::Main).is_empty(),
        "Main draws none of them: {:?}",
        tool_rows(&c, &View::Main)
    );
}

#[test]
fn the_older_recordings_subagent_stays_in_its_lane_too() {
    let lines: Vec<&str> = include_str!("../../../fuxx-acp/tests/fixtures/acp-claude-rich.jsonl")
        .lines()
        .filter(|l| {
            l.contains("\"id\":2,")
                || l.contains("subagent_update")
                || l.contains("session_message")
                || l.contains("parentToolUseId")
        })
        .collect();
    let (_, c) = played(&lines.join("\n"));
    assert_eq!(
        tool_rows(&c, &View::Lane("aeae3593293aede09".into())).len(),
        1
    );
    assert!(tool_rows(&c, &View::Main).is_empty());
}

/// A lane that works again (its session runs once more) keeps its steps out of Main: the resume's controls say so
/// too.
#[test]
fn a_resumed_lane_keeps_its_steps_out_of_main() {
    let (mut t, mut c) = played(SUBAGENT);
    let resume = serde_json::json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": MAIN,
        "update": {"sessionUpdate": "subagent_update", "sessionId": CHILD, "state": {"state": "running"}}}});
    let call = serde_json::json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": CHILD,
        "update": {"sessionUpdate": "tool_call", "toolCallId": "again", "title": "echo again", "kind": "execute",
        "status": "pending"}}});
    feed(&mut t, &mut c, &format!("{resume}\n{call}"));
    assert!(
        c.items()
            .iter()
            .any(|i| matches!(i, Item::Resumed { lane, .. } if lane == CHILD)),
        "it resumed"
    );
    assert!(tool_rows(&c, &View::Main).is_empty());
    assert_eq!(tool_rows(&c, &View::Lane(CHILD.into())).len(), 3);
}
