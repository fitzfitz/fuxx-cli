//! opencode's usage: its last 7 days, read from `opencode stats --days 7` (recorded 2026-12-05).

use super::*;
use crate::providers::UsageLimit;

#[test]
fn the_seven_days_from_its_stats() {
    let groups = read_usage(include_str!("../fixtures/opencode-stats.txt")).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "Last 7 days");
    assert_eq!(
        groups[0].limits,
        vec![
            UsageLimit::Text("Cost: $0.00".into()),
            UsageLimit::Text("Tokens: 178.8K in \u{b7} 1.5K out".into()),
            UsageLimit::Text("Sessions: 9".into()),
        ]
    );
}

/// Focus 5: opencode missing, or its stats look different: an error, never a half-read row.
#[test]
fn other_output_is_an_error() {
    for out in ["", "Error: not found", "\u{2502}Nothing  here \u{2502}"] {
        assert!(read_usage(out).is_err(), "{out:?}");
    }
}

#[test]
fn the_probe_asks_for_seven_days() {
    let probe = usage_probe();
    assert_eq!(probe.argv, ["opencode", "stats", "--days", "7"]);
    assert!(probe.stdin.is_empty() && probe.until.is_none() && probe.env.is_empty());
}
