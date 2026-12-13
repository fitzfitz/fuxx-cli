//! The status bar's usage strip (M11ap, the lead designer's spec): per agent its logo, how much
//! of its tightest limit is used, and when that resets. Pure: what the strip and its tooltip
//! say; `status_bar` draws it.

use crate::agent_catalog::{Catalogs, Lookup};
use crate::logos::Logo;
use fuxx_agent::providers::{Reset, UsageGroup, UsageLimit};

/// What the strip shows for one agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StripValue {
    /// Its tightest limit: how much is used, and how long until it resets (none: unknown, or
    /// said in words).
    Used { used: u8, reset_in: Option<i64> },
    /// Read for the first time, nothing to show yet.
    Reading,
}

/// One agent in the strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripAgent {
    pub name: &'static str,
    pub label: &'static str,
    pub logo: Option<Logo>,
    pub value: StripValue,
}

/// The agent's tightest limit in `groups` at `now_unix`: the most used, then the soonest reset;
/// with how long until it resets.
pub fn tightest(groups: &[UsageGroup], now_unix: i64) -> Option<(u8, Option<i64>)> {
    groups
        .iter()
        .flat_map(|g| &g.limits)
        .filter_map(|l| match l {
            UsageLimit::Read {
                left_pct, resets, ..
            } => {
                let reset_in = match resets {
                    Some(Reset::At(at)) => Some((*at - now_unix).max(0)),
                    _ => None,
                };
                Some((100 - (*left_pct).min(100), reset_in))
            }
            UsageLimit::Text(_) => None,
        })
        .min_by_key(|&(used, reset_in)| (std::cmp::Reverse(used), reset_in.unwrap_or(i64::MAX)))
}

/// `secs` until a reset in its largest unit: `5d`, `23h`, `51m`, `1m`, `now`.
pub fn short_reset(secs: i64) -> String {
    match secs {
        s if s <= 0 => "now".into(),
        s if s >= 86_400 => format!("{}d", s / 86_400),
        s if s >= 3_600 => format!("{}h", s / 3_600),
        s => format!("{}m", (s / 60).max(1)),
    }
}

/// The agents the strip shows, in a fixed order (Claude, then Antigravity): those with a
/// reading (or a live window), and those being read for the first time. One never read (its
/// read failed: most likely not installed) isn't shown.
pub fn strip_agents(catalogs: Option<&Catalogs>, now_unix: i64) -> Vec<StripAgent> {
    let Some(c) = catalogs else {
        return Vec::new();
    };
    fuxx_agent::providers::all()
        .iter()
        .filter(|p| p.usage_probe().is_some())
        .filter_map(|p| {
            let info = p.info();
            let value = match c.live_usage_at(info.name, now_unix) {
                Some(groups) => {
                    let (used, reset_in) = tightest(&groups, now_unix)?;
                    StripValue::Used { used, reset_in }
                }
                None if matches!(c.usage_last(info.name), Some(Lookup::Loading)) => {
                    StripValue::Reading
                }
                None => return None,
            };
            Some(StripAgent {
                name: info.name,
                label: info.label,
                logo: info.logo,
                value,
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "usage_strip_tests.rs"]
mod tests;
