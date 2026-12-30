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

/// A limit pushed while Claude works is laid over the last reading by its name (`Catalogs::live_usage`): the two agree.
#[test]
fn a_pushed_limit_has_the_name_the_reading_gives_it() {
    let claude = crate::providers::by_name("claude+acp").unwrap();
    let read = claude
        .read_usage(include_str!("../../fixtures/claude-usage.json"))
        .unwrap();
    let names: Vec<String> = read[0]
        .limits
        .iter()
        .filter_map(|l| match l {
            crate::providers::UsageLimit::Read { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect();
    let mut t = translator("claude+acp", &start(None));
    let push = r#"{"jsonrpc":"2.0","method":"quota/status_update","params":{"pools":[
        {"poolId":"plan","label":"Plan usage","meters":[{"meterId":"five_hour","usedPercent":1},{"meterId":"seven_day","usedPercent":2}]},
        {"poolId":"seven_day_fable","label":"Fable weekly","meters":[{"meterId":"seven_day","usedPercent":3}]}]}}"#;
    let (events, _) = decode(&mut t, &push.replace('\n', ""));
    let pushed: Vec<String> = events
        .iter()
        .filter_map(|e| match e {
            crate::providers::Event::RateLimit(l) => Some(l.limit.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(pushed, names);
}
