//! `quota/status_update` (draft): the account's limits, pushed whole when they change. Owns: its shape. Must not: name
//! a limit (the agent's profile does).

use crate::event::{LimitStatus, RateWindow};
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct QuotaStatus {
    pools: Vec<Pool>,
}

/// A group of limits: the plan's, a model's own.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Pool {
    pool_id: String,
    label: String,
    /// Each kept raw: a strange one is left out, not the push.
    meters: Vec<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meter {
    meter_id: String,
    #[serde(default)]
    used_percent: Option<f64>,
    #[serde(default)]
    resets_at: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

impl QuotaStatus {
    /// The limits `name` (pool, the pool's label, meter) has a name for.
    pub(crate) fn windows(
        self,
        name: impl Fn(&str, &str, &str) -> Option<String>,
    ) -> Vec<RateWindow> {
        let mut windows = Vec::new();
        for pool in self.pools {
            for meter in pool.meters {
                let Ok(meter) = serde_json::from_value::<Meter>(meter) else {
                    continue;
                };
                if let Some(limit) = name(&pool.pool_id, &pool.label, &meter.meter_id) {
                    windows.push(meter.into_window(limit));
                }
            }
        }
        windows
    }
}

impl Meter {
    fn into_window(self, limit: String) -> RateWindow {
        RateWindow {
            limit,
            state: match self.status.as_deref() {
                Some("warning") => LimitStatus::Close,
                Some("exceeded") => LimitStatus::Reached,
                _ => LimitStatus::Fine,
            },
            resets_at: self
                .resets_at
                .as_deref()
                .and_then(fuxx_base::dates::rfc3339_unix),
            used_pct: self.used_percent.map(|p| p.round().clamp(0.0, 100.0) as u8),
        }
    }
}
