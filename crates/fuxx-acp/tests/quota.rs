//! The account's limits as the agent pushes them while it works (`quota/status_update`), recorded from
//! `claude-agent-acp` 0.120.1 on 2026-12-30.

mod common;

use common::*;
use fuxx_acp::profiles::claude;
use fuxx_acp::{AcpEvent, LimitStatus, RateWindow};
use serde_json::{Value, json};

fn push(pools: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "quota/status_update", "params": {"pools": pools}})
        .to_string()
}

fn window(limit: &str, used: Option<u8>, resets_at: Option<i64>, state: LimitStatus) -> AcpEvent {
    AcpEvent::RateLimit(RateWindow {
        limit: limit.into(),
        state,
        resets_at,
        used_pct: used,
    })
}

const WEEK: i64 = 1_798_988_400; // 2027-01-03T15:00:00Z

#[test]
fn a_push_gives_each_limit_the_usage_reading_has() {
    let pools = json!([
        {"poolId": "plan", "label": "Plan usage", "url": "https://claude.ai/settings/usage", "state": "available", "meters": [
            {"meterId": "five_hour", "label": "5-hour limit", "usedPercent": 31.1, "window": "PT5H",
             "resetsAt": "2026-12-30T15:00:00.000Z", "status": "ok"},
            {"meterId": "seven_day", "label": "Weekly limit", "usedPercent": 95.6, "window": "P7D",
             "resetsAt": "2027-01-03T15:00:00.000Z", "status": "warning"},
            {"meterId": "seven_day_overage_included", "label": "Weekly limit (overage included)", "usedPercent": 1}]},
        {"poolId": "seven_day_fable", "label": "Fable weekly", "state": "available", "meters": [
            {"meterId": "seven_day", "label": "Weekly limit", "usedPercent": 100, "window": "P7D",
             "resetsAt": "2027-01-03T15:00:00.000Z", "status": "exceeded"}]},
        {"poolId": "extra_usage", "label": "Extra usage", "description": "Disabled by your organization",
         "state": "unavailable", "meters": [{"meterId": "monthly_cap", "usedPercent": 3}]}]);
    let (events, out) = feed(&mut ready_as(&claude::PROFILE, "s"), &push(pools));
    assert!(out.is_empty());
    assert_eq!(
        events,
        [
            window(
                "Current session",
                Some(31),
                Some(WEEK - 4 * 86_400),
                LimitStatus::Fine
            ),
            window(
                "Current week (all models)",
                Some(96),
                Some(WEEK),
                LimitStatus::Close
            ),
            window(
                "Current week (Fable)",
                Some(100),
                Some(WEEK),
                LimitStatus::Reached
            ),
        ]
    );
}

/// Review Focus 5: what the push doesn't say is not made up.
#[test]
fn a_limit_without_its_numbers_has_none() {
    let pools = json!([{"poolId": "plan", "meters": [{"meterId": "five_hour", "resetsAt": "soon"}, {"meterId": null}]},
                       {"poolId": "seven_day_opus", "label": "Opus weekly", "meters": [{"meterId": "seven_day"}]}]);
    let (events, _) = feed(&mut ready_as(&claude::PROFILE, "s"), &push(pools));
    assert_eq!(
        events,
        [
            window("Current session", None, None, LimitStatus::Fine),
            window("Current week (Opus)", None, None, LimitStatus::Fine),
        ]
    );
}

#[test]
fn another_agents_push_or_a_strange_one_says_nothing() {
    let pools = json!([{"poolId": "plan", "meters": [{"meterId": "five_hour", "usedPercent": 5}]}]);
    assert!(feed(&mut ready(), &push(pools)).0.is_empty());
    let mut c = ready_as(&claude::PROFILE, "s");
    assert!(feed(&mut c, &push(json!("none"))).0.is_empty());
}

/// Claude says a model's week in two ways, by its kind and by its pool: one limit, one name.
#[test]
fn a_models_week_has_one_name_however_it_is_said() {
    let said = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s", "update": {
        "sessionUpdate": "usage_update", "used": 1, "size": 2, "_meta": {"_claude/rateLimit": {"unifiedWindows": {
            "seven_day_opus": {"status": "allowed", "utilization": 0.5}}}}}}});
    let (events, _) = feed(&mut ready_as(&claude::PROFILE, "s"), &said.to_string());
    let limits: Vec<&AcpEvent> = events
        .iter()
        .filter(|e| matches!(e, AcpEvent::RateLimit(_)))
        .collect();
    assert_eq!(
        limits,
        [&window(
            "Current week (Opus)",
            Some(50),
            None,
            LimitStatus::Fine
        )]
    );
}
