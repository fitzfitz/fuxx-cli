//! How full Claude's context is (its windows, learned per model) and its usage limits, from a turn's
//! result and `rate_limit_event`s, and from its answer to `get_usage`.

use super::*;

/// Context windows learned from finished turns, by model, for every tab: a tab's first turn on a
/// model another tab already ran is live from its first call. In test builds each test thread has
/// its own (tests running side by side can't change each other's); `forget` empties it (each
/// screenshot scene starts from nothing, whatever ran before it).
#[cfg(not(any(test, feature = "test-support")))]
static WINDOWS: std::sync::LazyLock<std::sync::Mutex<HashMap<String, u64>>> =
    std::sync::LazyLock::new(Default::default);

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static WINDOWS: std::cell::RefCell<HashMap<String, u64>> = Default::default();
}

/// The learned windows, for `f` to read or change.
fn windows<R>(f: impl FnOnce(&mut HashMap<String, u64>) -> R) -> R {
    #[cfg(not(any(test, feature = "test-support")))]
    {
        let mut known = WINDOWS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut known)
    }
    #[cfg(any(test, feature = "test-support"))]
    {
        WINDOWS.with(|known| f(&mut known.borrow_mut()))
    }
}

/// Model `model`'s learned context window.
pub(super) fn learned_window(model: &str) -> Option<u64> {
    windows(|known| known.get(model).copied())
}

/// Model `model`'s context window, learned from a finished turn.
pub(super) fn learn_window(model: &str, window: u64) {
    windows(|known| known.insert(model.to_string(), window));
}

/// Everything learned for every tab, forgotten.
pub(crate) fn forget() {
    windows(HashMap::clear);
}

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

/// A row of Claude's usage (`SDKUsageReport`'s `limits`) as a limit; none without a percent (never a made-up number).
pub(super) fn usage_row(row: &Value) -> Option<UsageLimit> {
    let used = row["percent"].as_f64()?.round().clamp(0.0, 100.0) as u8;
    Some(UsageLimit::Read {
        name: row_name(row),
        left_pct: 100 - used,
        resets: row["resets_at"]
            .as_str()
            .and_then(fuxx_base::dates::rfc3339_unix),
    })
}

/// A row's name: the session and the week as a turn's windows are named (`Catalogs::live_usage` matches them by it), a
/// model's or a surface's week by its label; any other kind keeps its raw name.
fn row_name(row: &Value) -> String {
    let scope = ["model", "surface"]
        .iter()
        .find_map(|of| row["scope"][*of]["display_name"].as_str());
    match (row["kind"].as_str().unwrap_or_default(), scope) {
        ("session", _) => limit_name("five_hour"),
        ("weekly_all", _) => limit_name("seven_day"),
        ("weekly_scoped", Some(of)) => format!("Current week ({of})"),
        (other, _) => other.to_string(),
    }
}

/// A `rate_limit_event`'s limit as Claude's `/usage` names it (any other type keeps its raw name).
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
