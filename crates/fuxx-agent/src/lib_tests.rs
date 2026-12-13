use super::agent_conversation::{Conversation, Item};
use super::providers::by_name;

/// The crate builds and runs alone: Claude's recorded hello reads as its reply.
#[test]
fn agent_builds_alone() {
    let mut t = by_name("claude").expect("claude").translator();
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    for line in include_str!("providers/fixtures/claude-text.jsonl").lines() {
        for e in t.decode(line) {
            c.apply(e);
        }
    }
    match c.items().last() {
        Some(Item::Agent { text, done, .. }) => {
            assert_eq!(text, "Hello!");
            assert!(*done);
        }
        other => panic!("not an agent reply: {other:?}"),
    }
}
