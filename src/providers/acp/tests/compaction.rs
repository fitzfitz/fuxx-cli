//! The translator passes the agent's compaction on (the compaction chore, 2026-12-05): live, and in a resume's
//! replay.

use super::{INIT_NEW, decode, start, translator, update};
use crate::providers::{Compaction, Event, Past};
use serde_json::json;

#[test]
fn the_translator_passes_it_on() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let line = update(
        json!({"sessionUpdate": "compaction_update", "compactionId": "c1", "status": "completed"}),
    );
    let (events, _) = decode(&mut t, &line);
    assert_eq!(
        events,
        [Event::Compaction {
            id: "c1".into(),
            state: Compaction::Done
        }]
    );
}

#[test]
fn a_replayed_compaction_lands_in_the_history() {
    let id = "3ec2e06d-d633-4db5-b673-36c7c4baa6f5";
    let mut t = translator("agy+acp", &start(Some(id)));
    let fixture = include_str!("../../../../crates/fuxx-acp/tests/fixtures/acp-agy-load.jsonl");
    let replayed = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": id,
        "update": {"sessionUpdate": "compaction_update", "compactionId": "k1", "status": "completed"}}});
    let mut lines: Vec<String> = fixture.lines().map(String::from).collect();
    lines.insert(3, replayed.to_string());
    let (events, _) = decode(&mut t, &lines.join("\n"));
    let Some(Event::History(past)) = events.first() else {
        panic!("{events:?}")
    };
    assert!(past.contains(&Past::Event(Event::Compaction {
        id: "k1".into(),
        state: Compaction::Done
    })));
}
