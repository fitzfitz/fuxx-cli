//! Claude's usage read (`get_usage`, recorded from Claude Code 2.1.358 on 2026-12-30): its rows, never its sentences.

use super::*;

const USAGE: &str = include_str!("../fixtures/claude-usage.json");

/// 2026-12-30 15:00 UTC and 2027-01-03 15:00 UTC.
const SESSION_RESET: i64 = 1_798_642_800;
const WEEK_RESET: i64 = 1_798_988_400;

/// Claude's answer with `rate_limits`.
fn answer(rate_limits: Value) -> String {
    json!({"type": "control_response", "response": {"subtype": "success", "request_id": USAGE_ID,
        "response": {"rate_limits": rate_limits}}})
    .to_string()
}

fn read(name: &str, left_pct: u8, resets: Option<i64>) -> UsageLimit {
    UsageLimit::Read {
        name: name.into(),
        left_pct,
        resets,
    }
}

/// The names of the rows `limits` (Claude's) become.
fn names(limits: Value) -> Vec<String> {
    CLAUDE
        .read_usage(&answer(json!({"limits": limits})))
        .unwrap()[0]
        .limits
        .iter()
        .map(|l| match l {
            UsageLimit::Read { name, .. } => name.clone(),
            UsageLimit::Text(text) => panic!("not a limit: {text}"),
        })
        .collect()
}

#[test]
fn every_row_is_a_limit_with_its_use_and_its_reset() {
    let groups = CLAUDE.read_usage(USAGE).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!((groups[0].name.as_str(), &groups[0].about), ("", &None));
    assert_eq!(
        groups[0].limits,
        [
            read("Current session", 88, Some(SESSION_RESET)),
            read("Current week (all models)", 46, Some(WEEK_RESET)),
            read("Current week (Fable)", 66, Some(WEEK_RESET)),
        ]
    );
}

/// `Catalogs::live_usage` puts a turn's windows over the read by name.
#[test]
fn the_session_and_week_rows_are_named_as_a_turns_windows_are() {
    assert_eq!(
        names(json!([{"kind": "session", "percent": 1}, {"kind": "weekly_all", "percent": 2}])),
        [limit_name("five_hour"), limit_name("seven_day")]
    );
}

/// A model's week too: a turn says its kind, the reading its label.
#[test]
fn a_models_week_is_named_as_its_row_is() {
    let row = |model: &str| json!([{"kind": "weekly_scoped", "percent": 1, "scope": {"model": {"display_name": model}}}]);
    assert_eq!(names(row("Opus")), [limit_name("seven_day_opus")]);
    assert_eq!(names(row("Sonnet")), [limit_name("seven_day_sonnet")]);
    assert_eq!(limit_name("overage"), "overage");
}

#[test]
fn a_row_of_a_kind_fuxx_does_not_know_keeps_claudes_name_for_it() {
    assert_eq!(
        names(json!([
            {"kind": "monthly", "percent": 3},
            {"kind": "weekly_scoped", "percent": 4, "scope": {"surface": {"display_name": "Cowork"}}},
            {"kind": "weekly_scoped", "percent": 5, "scope": null},
        ])),
        ["monthly", "Current week (Cowork)", "weekly_scoped"]
    );
}

#[test]
fn a_row_with_no_percent_is_left_out_and_one_with_no_reset_is_kept() {
    let out = answer(json!({"limits": [
        {"kind": "session", "percent": null, "resets_at": null},
        {"kind": "weekly_all", "percent": 53.6, "resets_at": null},
    ]}));
    assert_eq!(
        CLAUDE.read_usage(&out).unwrap()[0].limits,
        [read("Current week (all models)", 46, None)]
    );
}

#[test]
fn no_answer_a_refusal_and_no_rows_are_errors() {
    let refused = json!({"type": "control_response", "response": {"subtype": "error",
        "request_id": USAGE_ID, "error": "Unsupported control request subtype: get_usage"}});
    for out in [
        String::new(),
        "not json".into(),
        refused.to_string(),
        answer(Value::Null),
        answer(json!({"limits": null})),
    ] {
        assert_eq!(
            CLAUDE.read_usage(&out),
            Err("Couldn't read usage".into()),
            "{out}"
        );
    }
}

#[test]
fn the_probe_asks_without_a_turn_or_a_transcript_and_ends_at_the_answer() {
    let p = CLAUDE.usage_probe().expect("claude has usage");
    assert_eq!(
        p.argv,
        [
            "claude",
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--no-session-persistence"
        ]
    );
    let asked: Vec<Value> = p
        .stdin
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        asked,
        [json!({"type": "control_request", "request_id": USAGE_ID,
            "request": {"subtype": "get_usage", "skip_behaviors": true}})]
    );
    let until = p.until.expect("it keeps running");
    let hook = json!({"type": "system", "subtype": "hook_started", "hook_event": "SessionStart"});
    assert!(!until(&hook.to_string()), "your hooks' lines come first");
    assert!(until(USAGE.trim()), "the answer");
    // A refusal ends it too (an older Claude Code), not the deadline.
    assert!(until(
        &json!({"type": "control_response", "response": {"subtype": "error", "request_id": USAGE_ID}})
            .to_string()
    ));
}
