//! How full Claude's context is (its windows, learned per model) and its usage limits, from a turn's
//! result and `rate_limit_event`s.

use super::*;

/// Context windows learned from finished turns, by model, for every tab: a tab's first turn on a
/// model another tab already ran is live from its first call.
pub(super) static WINDOWS: std::sync::LazyLock<std::sync::Mutex<HashMap<String, u64>>> =
    std::sync::LazyLock::new(Default::default);

/// The context window a `result` event reports: the session model's (`model`, from init), else
/// the largest one reported.
pub(super) fn result_window(result: &Value, model: Option<&str>) -> Option<u64> {
    let usage = result["modelUsage"].as_object()?;
    model
        .and_then(|m| usage.get(m))
        .and_then(|m| m["contextWindow"].as_u64())
        .or_else(|| {
            usage
                .values()
                .filter_map(|m| m["contextWindow"].as_u64())
                .max()
        })
        .filter(|w| *w > 0)
}

/// The tokens a model call read: its input, cached and newly cached.
pub(super) fn tokens_in(usage: &Value) -> u64 {
    [
        "input_tokens",
        "cache_read_input_tokens",
        "cache_creation_input_tokens",
    ]
    .iter()
    .map(|k| usage[*k].as_u64().unwrap_or(0))
    .sum()
}

/// `used` as a whole percent of `window`, at most 100.
pub(super) fn share(used: u64, window: u64) -> u8 {
    (used * 100 / window).min(100) as u8
}

/// The share of the context window the last model call used, from a `result` event.
pub(super) fn context_pct(result: &Value, model: Option<&str>) -> Option<u8> {
    let window = result_window(result, model)?;
    let last = result["usage"]["iterations"].as_array()?.last()?;
    Some(share(tokens_in(last), window))
}

/// `name: N% used · resets Nov 17 at 8:09pm (UTC)` as a limit with the percent left
/// (the `· resets …` part may be missing); any other line stays text.
pub(super) fn usage_line(line: &str) -> UsageLimit {
    let read = || {
        let (name, rest) = line.split_once(": ")?;
        let (used, rest) = rest.split_once("% used")?;
        let used: u8 = used.trim().parse().ok().filter(|u| *u <= 100)?;
        let resets = match rest.trim().strip_prefix("· resets ") {
            Some(when) => Some(Reset::Words(strip_zone(when.trim()).to_string())),
            None if rest.trim().is_empty() => None,
            None => return None,
        };
        Some(UsageLimit::Read {
            name: name.to_string(),
            left_pct: 100 - used,
            resets,
        })
    };
    read().unwrap_or_else(|| UsageLimit::Text(line.to_string()))
}

/// `Nov 17 at 8:09pm (UTC)` without its trailing zone.
pub(super) fn strip_zone(when: &str) -> &str {
    match when.rsplit_once(" (") {
        Some((time, zone)) if zone.ends_with(')') => time,
        _ => when,
    }
}

/// A `rate_limit_event`'s limit as `/usage` names it (any other type keeps its raw name).
pub(super) fn limit_name(kind: &str) -> String {
    match kind {
        "five_hour" => "Current session",
        "seven_day" => "Current week (all models)",
        other => other,
    }
    .to_string()
}

pub(super) fn rate_limit(v: &Value) -> Vec<Event> {
    let info = &v["rate_limit_info"];
    let Some(kind) = info["rateLimitType"].as_str() else {
        return Vec::new();
    };
    let Some(mut first) = window_limit(kind, info) else {
        return Vec::new();
    };
    // An ordinary ("allowed") line says its own window's use only in `unifiedWindows` (the
    // review's finding 1): take it, and its reset, from there.
    if let Some(own) = info["unifiedWindows"]
        .get(kind)
        .and_then(|w| window_limit(kind, w))
    {
        first.used_pct = first.used_pct.or(own.used_pct);
        first.resets_at = first.resets_at.or(own.resets_at);
    }
    // M11ap: the other windows the line carries (`unifiedWindows`), each with its own status,
    // use and reset: Claude's usage, live while it works.
    let others = info["unifiedWindows"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| name.as_str() != kind)
        .filter_map(|(name, w)| window_limit(name, w));
    std::iter::once(first)
        .chain(others)
        .map(Event::RateLimit)
        .collect()
}

/// One rate-limit window (`five_hour`, `seven_day`, …): its status, reset and use.
pub(super) fn window_limit(kind: &str, w: &Value) -> Option<RateLimit> {
    let state = match w["status"].as_str() {
        Some("allowed") => LimitState::Fine,
        Some("allowed_warning") => LimitState::Close,
        Some("rejected") => LimitState::Reached,
        _ => return None,
    };
    Some(RateLimit {
        limit: limit_name(kind),
        state,
        resets_at: w["resetsAt"].as_i64(),
        used_pct: w["utilization"]
            .as_f64()
            .map(|u| (u * 100.0).round().clamp(0.0, 100.0) as u8),
    })
}
