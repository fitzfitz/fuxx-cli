//! `/new` and `/clear` on the Native side (M11ay): the old conversation is cleared, then the new session starts;
//! `/compact` reaches Codex as its own request and other agents not at all.

use super::{INIT_NEW, decode, method, start, translator};
use crate::providers::{Action, Event, Fresh, by_name};

#[test]
fn new_conversation_clears_then_starts() {
    let mut t = translator("claude+acp", &start(None));
    decode(&mut t, INIT_NEW);
    let out = t.encode(&Action::NewConversation);
    assert_eq!(
        out.iter().map(|l| method(l)).collect::<Vec<_>>(),
        ["session/new"]
    );
    let (events, _) = decode(
        &mut t,
        r#"{"jsonrpc":"2.0","id":3,"result":{"sessionId":"s-2"}}"#,
    );
    assert_eq!(events.first(), Some(&Event::Cleared));
    assert!(events.contains(&Event::Started {
        conversation: "s-2".into(),
        model: None
    }));
}

#[test]
fn every_native_agent_starts_fresh_in_place_and_only_codex_compacts() {
    for name in ["claude+acp", "agy+acp", "codex", "opencode", "gemini"] {
        let p = by_name(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(p.fresh(), Fresh::InPlace, "{name}");
        assert_eq!(p.compacts(), name == "codex", "{name}");
    }
}
