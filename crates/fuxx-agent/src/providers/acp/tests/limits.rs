//! View Usage asks Codex for its windows (the compaction chore, 2026-12-05); the other Native agents write nothing.

use super::{decode, start, translator};
use crate::providers::Action;

#[test]
fn read_limits_reaches_codex_only() {
    let mut codex = translator("codex", &start(None));
    // initialize (1) answered, then thread/start (4): the thread is open.
    decode(
        &mut codex,
        "{\"id\":1,\"result\":{}}\n{\"id\":4,\"result\":{\"thread\":{\"id\":\"t1\"}}}",
    );
    let lines = codex.encode(&Action::ReadLimits);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("\"account/rateLimits/read\""),
        "{lines:?}"
    );
    for id in ["claude+acp", "opencode", "gemini"] {
        let mut t = translator(id, &start(None));
        assert!(t.encode(&Action::ReadLimits).is_empty(), "{id}");
    }
}
